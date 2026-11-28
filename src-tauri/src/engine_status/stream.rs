//! Run one program and hand back each line it prints, as it prints it.
//!
//! The streaming sibling of `run::run_capture`. Nothing is logged from this
//! module, on any path: a CLI's output can carry account details.

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;

/// How long a child gets to act on SIGINT before it is killed.
const GRACE: Duration = Duration::from_secs(3);

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The program ran to its own end. `code` is `None` when a signal ended it.
    Exited { code: Option<i32> },
    TimedOut,
    Cancelled,
    /// `program` is not an absolute path, or could not be started.
    NotStarted,
}

/// A cancel switch: clone it, hand one copy to `run_streaming`, call
/// `cancel()` on another.
#[derive(Clone)]
pub struct CancelToken {
    tx: Arc<watch::Sender<bool>>,
    rx: watch::Receiver<bool>,
}

impl CancelToken {
    pub fn new() -> Self {
        let (tx, rx) = watch::channel(false);
        Self { tx: Arc::new(tx), rx }
    }

    pub fn cancel(&self) {
        let _ = self.tx.send(true);
    }

    async fn cancelled(&mut self) {
        // The sender lives in this token, so the channel cannot close under us.
        let _ = self.rx.wait_for(|c| *c).await;
    }
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

/// Run `program` and call `on_line` with each stdout line, without its
/// newline; a last line with no newline is delivered too.
///
/// - No shell. The environment is cleared: the child gets only `envs`, so
///   nothing of this process (`CLAUDE_CODE_CHILD_SESSION` included) leaks in.
/// - `stdin` is written in full, then closed. Stderr is discarded.
/// - On cancel or timeout the child gets SIGINT, then `GRACE`, then is killed
///   and reaped before this returns. Only that one process is signalled.
/// - `kill_on_drop(true)`: dropping this future kills the child.
pub async fn run_streaming(
    program: &Path,
    args: &[String],
    stdin: Option<&[u8]>,
    envs: &[(String, String)],
    cwd: &Path,
    timeout: Duration,
    mut cancel: CancelToken,
    mut on_line: impl FnMut(&str),
) -> Ended {
    if !program.is_absolute() {
        return Ended::NotStarted;
    }
    let Ok(mut child) = Command::new(program)
        .args(args)
        .env_clear()
        .envs(envs.iter().map(|(k, v)| (k, v)))
        .current_dir(cwd)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        return Ended::NotStarted;
    };

    let input = child.stdin.take();
    let Some(output) = child.stdout.take() else {
        let _ = child.kill().await;
        return Ended::NotStarted;
    };

    // The child is owned out here, as in `run_capture`: dropping the select
    // below runs none of the future's remaining code, so the stop is done here.
    let finished = {
        let work = async {
            let feed = async {
                if let (Some(mut pipe), Some(bytes)) = (input, stdin) {
                    // A child that exits without reading answers through its status.
                    let _ = pipe.write_all(bytes).await;
                    let _ = pipe.shutdown().await;
                }
            };
            let read = async {
                let mut reader = BufReader::new(output);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            if buf.last() == Some(&b'\n') {
                                buf.pop();
                            }
                            on_line(&String::from_utf8_lossy(&buf));
                        }
                    }
                }
            };
            tokio::join!(feed, read);
            child.wait().await
        };
        tokio::select! {
            status = work => Ok(status),
            _ = tokio::time::sleep(timeout) => Err(Ended::TimedOut),
            _ = cancel.cancelled() => Err(Ended::Cancelled),
        }
    };

    match finished {
        Ok(status) => Ended::Exited { code: status.ok().and_then(|s| s.code()) },
        Err(why) => {
            if let Some(pid) = child.id() {
                // SAFETY: the child is ours and not yet reaped, so the pid is not reused.
                unsafe { libc::kill(pid as i32, libc::SIGINT) };
            }
            if tokio::time::timeout(GRACE, child.wait()).await.is_err() {
                let _ = child.kill().await;
            }
            why
        }
    }
}
