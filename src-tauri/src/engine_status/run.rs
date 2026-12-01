//! Run one program, once, and keep what it printed.
//!
//! The helpers here are named for what the child inherits: `run_capture_inheriting` and `run_capture_both_inheriting`
//! give it this process's whole environment (an engine's probe may need that engine's own keys), so a caller picks
//! that on purpose.
//!
//! Nothing is logged from this module, on any path: a CLI's output can carry
//! account details and its arguments can carry names.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

/// What a program that ran to completion printed.
///
/// There is no stderr field: `run_capture_inheriting` discards stderr at spawn. A caller
/// that needs it uses `run_capture_both_inheriting`. Neither stream is ever logged.
pub struct Captured {
    /// Whether the program exited with status 0. `false` means it ran and
    /// refused, which a caller must be able to tell from "did not run".
    pub ok: bool,
    /// Everything written to stdout, with invalid UTF-8 replaced.
    pub stdout: String,
}

/// Run `program` with `args` and wait for it, for at most `timeout`.
///
/// `None` means the program produced no result: `program` is not an absolute
/// path, it could not be started, or it was still running at `timeout`. A
/// program that exits non-zero is `Some` with `ok: false`.
///
/// - No shell is involved. `args` reach the program as written, one argv
///   entry each.
/// - `envs` are added to the environment this process has. A CLI that is a
///   `#!/usr/bin/env node` script finds `node` only through a `PATH` entry
///   here; `resolve::search_path` is the value to pass.
/// - `stdin` bytes are written in full and the pipe is then closed, so the
///   program sees end of input. Without `stdin` the program reads
///   `/dev/null`. A value that must not appear in a process listing goes
///   here, never in `args`.
/// - On timeout the program is killed and reaped before this returns. Only
///   that one process: anything it started itself is not signalled.
///
/// The spawn carries `kill_on_drop(true)`, so dropping this future also kills
/// the program.
pub async fn run_capture_inheriting(
    program: &Path,
    args: &[&str],
    stdin: Option<&[u8]>,
    envs: &[(&str, &str)],
    timeout: Duration,
) -> Option<Captured> {
    let both = capture(program, args, stdin, envs, timeout, false, false).await?;
    Some(Captured { ok: both.ok, stdout: both.stdout })
}

/// What a program that ran to completion printed, on each stream.
pub struct CapturedBoth {
    pub ok: bool,
    pub stdout: String,
    /// Everything written to stderr, with invalid UTF-8 replaced. Codex writes
    /// its sign-in status here. Never log it or send it over IPC.
    pub stderr: String,
}

/// `run_capture_inheriting` that keeps stderr too. Same parameters, same `None` cases,
/// same timeout and kill behaviour.
pub async fn run_capture_both_inheriting(
    program: &Path,
    args: &[&str],
    stdin: Option<&[u8]>,
    envs: &[(&str, &str)],
    timeout: Duration,
) -> Option<CapturedBoth> {
    capture(program, args, stdin, envs, timeout, true, false).await
}

/// `run_capture_inheriting` for a vendor CLI (`gh`, `claude`): the child gets only what `vendor_env_allows`
/// names from this process's environment, plus `envs`. `envs` are added after, so a caller can still pass one
/// on purpose. A spawn of `gh` goes through `vendor_cli::run`, which calls this, so a new one is scrubbed by default.
pub async fn run_capture_scrubbed(
    program: &Path,
    args: &[&str],
    stdin: Option<&[u8]>,
    envs: &[(&str, &str)],
    timeout: Duration,
) -> Option<Captured> {
    let both = capture(program, args, stdin, envs, timeout, false, true).await?;
    Some(Captured { ok: both.ok, stdout: both.stdout })
}

/// The one list of what a vendor CLI child inherits, by name (an allowlist: a provider key, `AWS_*`, an
/// `*_TOKEN` or any variable this does not name is not passed on, and nothing needs listing to be dropped).
/// Exactly: `PATH`, `HOME`, `USER`, `LOGNAME`, `SHELL`, `TMPDIR`, `TERM`, `LANG`, `TZ`, the proxy variables in
/// either case, the certificate variables Go and node read (`SSL_CERT_FILE`, `SSL_CERT_DIR`,
/// `NODE_EXTRA_CA_CERTS`) and `CLAUDE_CONFIG_DIR`. By prefix: `GH_` and `GITHUB_` (the person's own `gh`
/// credentials and config), `LC_` (locale) and `XDG_` (where `gh` finds its config).
pub fn vendor_env_allows(name: &str) -> bool {
    const EXACT: [&str; 22] = [
        "PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "TERM", "LANG", "TZ", "HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "no_proxy", "all_proxy", "SSL_CERT_FILE",
        "SSL_CERT_DIR", "NODE_EXTRA_CA_CERTS", "CLAUDE_CONFIG_DIR", "__CF_USER_TEXT_ENCODING",
    ];
    EXACT.contains(&name) || ["GH_", "GITHUB_", "LC_", "XDG_"].iter().any(|p| name.len() > p.len() && name.starts_with(p))
}

async fn capture(
    program: &Path,
    args: &[&str],
    stdin: Option<&[u8]>,
    envs: &[(&str, &str)],
    timeout: Duration,
    keep_stderr: bool,
    scrub: bool,
) -> Option<CapturedBoth> {
    if !program.is_absolute() {
        return None;
    }

    let mut command = Command::new(program);
    if scrub {
        for (name, _) in std::env::vars_os() {
            if name.to_str().map_or(true, |n| !vendor_env_allows(n)) {
                command.env_remove(&name);
            }
        }
    }
    let mut child = command
        .args(args)
        .envs(envs.iter().copied())
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(if keep_stderr { Stdio::piped() } else { Stdio::null() })
        .kill_on_drop(true)
        .spawn()
        .ok()?;

    let input = child.stdin.take();
    let output = child.stdout.take();
    let errput = child.stderr.take();

    // The child is owned outside the timed future, as in `mcp::probe::probe`:
    // a timeout drops that future without running any more of it, so the kill
    // has to happen out here.
    let exchange = async {
        let mut output = output?;
        let mut printed = Vec::new();
        let mut complained = Vec::new();
        // Read beside stdout: a program that fills one pipe while this waits on
        // the other would block both.
        let drain = async {
            if let Some(mut pipe) = errput {
                let _ = pipe.read_to_end(&mut complained).await;
            }
        };
        // Written and read at once. A program that prints more than a pipe
        // holds before it has read its input would otherwise block both sides.
        let feed = async {
            if let (Some(mut pipe), Some(bytes)) = (input, stdin) {
                // A program may exit without reading its input; that is its
                // answer, reported through its exit status, not a failure here.
                let _ = pipe.write_all(bytes).await;
                let _ = pipe.shutdown().await;
            }
        };
        let (_, _, read) = tokio::join!(feed, drain, output.read_to_end(&mut printed));
        read.ok()?;
        Some((printed, complained))
    };

    let finished = tokio::time::timeout(timeout, async {
        let (printed, complained) = exchange.await?;
        let status = child.wait().await.ok()?;
        Some(CapturedBoth {
            ok: status.success(),
            stdout: String::from_utf8_lossy(&printed).into_owned(),
            stderr: String::from_utf8_lossy(&complained).into_owned(),
        })
    })
    .await;

    match finished {
        Ok(result) => result,
        Err(_) => {
            let _ = child.kill().await;
            None
        }
    }
}
