//! `engine_status::stream::run_streaming`: lines as they print, cancel,
//! timeout and drop. Every program is a `#!/bin/sh` script in a temp dir; the
//! child's environment is cleared by the runner, so no variable of the
//! developer's shell reaches it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tauri_app_lib::engine_status::stream::{run_streaming, CancelToken, Ended};

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn is_alive(pid: i32) -> bool {
    // SAFETY: signal 0 sends nothing; it only asks whether the pid exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

const LONG: Duration = Duration::from_secs(20);

async fn collect(program: &Path, stdin: Option<&[u8]>, envs: &[(String, String)], cwd: &Path) -> (Vec<String>, Ended) {
    let mut lines = Vec::new();
    let ended =
        run_streaming(program, &[], stdin, envs, cwd, LONG, CancelToken::new(), |l| lines.push(l.to_string())).await;
    (lines, ended)
}

#[tokio::test]
async fn lines_arrive_in_order_before_exit() {
    let tmp = tempfile::tempdir().unwrap();
    let p = script(tmp.path(), "fake", "echo a\n/bin/sleep 0.2\necho b");
    let (lines, ended) = collect(&p, None, &[], tmp.path()).await;
    assert_eq!(lines, ["a", "b"]);
    assert!(matches!(ended, Ended::Exited { code: Some(0) }));
}

#[tokio::test]
async fn stdin_is_written_and_closed() {
    let tmp = tempfile::tempdir().unwrap();
    let p = script(tmp.path(), "fake", "/bin/cat");
    let (lines, ended) = collect(&p, Some(b"hello\n"), &[], tmp.path()).await;
    assert_eq!(lines, ["hello"]);
    assert!(matches!(ended, Ended::Exited { code: Some(0) }));
}

#[tokio::test]
async fn the_child_runs_in_cwd() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().join("work");
    std::fs::create_dir(&work).unwrap();
    let p = script(tmp.path(), "fake", "/bin/pwd -P");
    let (lines, _) = collect(&p, None, &[], &work).await;
    assert_eq!(lines, [work.canonicalize().unwrap().to_str().unwrap()]);
}

#[tokio::test]
async fn cancel_sends_sigint_then_kills_a_child_that_ignores_it() {
    let tmp = tempfile::tempdir().unwrap();
    let log = tmp.path().join("log");
    let pid_file = tmp.path().join("pid");
    let p = script(
        tmp.path(),
        "fake",
        &format!(
            "echo $$ > '{pid}'\ntrap 'echo int >> \"{log}\"' INT\necho ready\nwhile :; do /bin/sleep 0.1 & wait; done",
            pid = pid_file.display(),
            log = log.display()
        ),
    );
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    let started = Instant::now();
    let ended = run_streaming(&p, &[], None, &[], tmp.path(), LONG, cancel, |l| {
        if l == "ready" {
            trigger.cancel();
        }
    })
    .await;
    assert!(matches!(ended, Ended::Cancelled), "got a different end");
    assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
    assert!(std::fs::read_to_string(&log).unwrap().contains("int"));
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    assert!(!is_alive(pid), "the child must be gone, and reaped");
}

#[tokio::test]
async fn a_timeout_ends_as_timed_out() {
    let tmp = tempfile::tempdir().unwrap();
    let p = script(tmp.path(), "fake", "exec /bin/sleep 30");
    let started = Instant::now();
    let ended =
        run_streaming(&p, &[], None, &[], tmp.path(), Duration::from_millis(300), CancelToken::new(), |_| {}).await;
    assert!(matches!(ended, Ended::TimedOut));
    assert!(started.elapsed() < Duration::from_secs(6));
}

#[tokio::test]
async fn a_relative_program_is_not_started() {
    let tmp = tempfile::tempdir().unwrap();
    let ended =
        run_streaming(Path::new("fake"), &[], None, &[], tmp.path(), LONG, CancelToken::new(), |_| {}).await;
    assert!(matches!(ended, Ended::NotStarted));
}

#[tokio::test]
async fn a_partial_last_line_is_delivered() {
    let tmp = tempfile::tempdir().unwrap();
    let p = script(tmp.path(), "fake", "printf x");
    let (lines, _) = collect(&p, None, &[], tmp.path()).await;
    assert_eq!(lines, ["x"]);
}

#[tokio::test]
async fn the_child_gets_only_the_envs_passed() {
    let tmp = tempfile::tempdir().unwrap();
    // A canary only; nothing else in this file reads FOO.
    std::env::set_var("FOO", "1");
    let p = script(tmp.path(), "fake", "/usr/bin/env");
    let (lines, _) = collect(&p, None, &[("BAR".into(), "2".into())], tmp.path()).await;
    assert!(lines.iter().any(|l| l == "BAR=2"));
    // The shell adds a few of its own; every other variable of this process must be absent.
    for (key, _) in std::env::vars() {
        if matches!(key.as_str(), "PWD" | "OLDPWD" | "SHLVL" | "_") {
            continue;
        }
        assert!(!lines.iter().any(|l| l.starts_with(&format!("{key}="))), "{key} leaked");
    }
}

async fn read_pid(path: &Path) -> i32 {
    // Returns the moment the file is there, so a long limit costs a passing run nothing.
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(t) = std::fs::read_to_string(path) {
            if let Ok(pid) = t.trim().parse() {
                return pid;
            }
        }
        assert!(Instant::now() < deadline, "pid file never filled");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn gone(pid: i32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while is_alive(pid) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    !is_alive(pid)
}

#[tokio::test]
async fn dropping_the_run_kills_the_child_and_its_group() {
    let tmp = tempfile::tempdir().unwrap();
    let pid_file = tmp.path().join("pid");
    let gpid_file = tmp.path().join("gpid");
    let p = script(
        tmp.path(),
        "fake",
        &format!(
            "/bin/sleep 30 &\necho $! > '{g}.tmp'\nmv '{g}.tmp' '{g}'\necho $$ > '{p}.tmp'\nmv '{p}.tmp' '{p}'\nwhile :; do /bin/sleep 0.1; done",
            g = gpid_file.display(),
            p = pid_file.display()
        ),
    );
    let run = run_streaming(&p, &[], None, &[], tmp.path(), LONG, CancelToken::new(), |_| {});
    // Drop the run once the script has written both pid files, as an app exit would drop it. A fixed
    // wait dropped it before a loaded machine had started the script, and the pid files never came.
    let ready = async { (read_pid(&pid_file).await, read_pid(&gpid_file).await) };
    let (pid, gpid) = tokio::select! {
        ended = run => panic!("the run ended before the script was up: {ended:?}"),
        pids = ready => pids,
    };
    assert!(gone(pid).await, "the child outlived the dropped run");
    assert!(gone(gpid).await, "the grandchild outlived the dropped run");
}

#[tokio::test]
async fn cancel_kills_the_whole_group() {
    let tmp = tempfile::tempdir().unwrap();
    let gpid_file = tmp.path().join("gpid");
    let p = script(
        tmp.path(),
        "fake",
        &format!(
            "/bin/sleep 30 &\necho $! > '{g}'\ntrap '' INT\necho ready\nwhile :; do /bin/sleep 0.1; done",
            g = gpid_file.display()
        ),
    );
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    let ended = run_streaming(&p, &[], None, &[], tmp.path(), LONG, cancel, |l| {
        if l == "ready" {
            trigger.cancel();
        }
    })
    .await;
    assert_eq!(ended, Ended::Cancelled);
    let gpid = read_pid(&gpid_file).await;
    assert!(gone(gpid).await, "the grandchild outlived the run");
}

#[tokio::test]
async fn the_tail_printed_after_sigint_is_delivered() {
    let tmp = tempfile::tempdir().unwrap();
    let p = script(tmp.path(), "fake", "trap 'echo bye; exit 0' INT\necho ready\n/bin/sleep 30 &\nwait");
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    let mut lines = Vec::new();
    let ended = run_streaming(&p, &[], None, &[], tmp.path(), LONG, cancel, |l| {
        lines.push(l.to_string());
        if l == "ready" {
            trigger.cancel();
        }
    })
    .await;
    assert_eq!(ended, Ended::Cancelled);
    assert_eq!(lines, ["ready", "bye"]);
}

#[tokio::test]
async fn a_clean_exit_with_a_grandchild_holding_the_pipe_is_exited() {
    let tmp = tempfile::tempdir().unwrap();
    let gpid_file = tmp.path().join("gpid");
    let p = script(tmp.path(), "fake", &format!("/bin/sleep 30 &\necho $! > '{}'\necho hi", gpid_file.display()));
    let started = Instant::now();
    let (lines, ended) = collect(&p, None, &[], tmp.path()).await;
    assert_eq!(ended, Ended::Exited { code: Some(0) });
    assert_eq!(lines, ["hi"]);
    assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
    let gpid = read_pid(&gpid_file).await;
    assert!(gone(gpid).await, "the leftover group member survived");
}

#[tokio::test]
async fn a_missing_absolute_program_is_not_started() {
    let tmp = tempfile::tempdir().unwrap();
    let ended =
        run_streaming(&tmp.path().join("nope"), &[], None, &[], tmp.path(), LONG, CancelToken::new(), |_| {}).await;
    assert_eq!(ended, Ended::NotStarted);
}

#[test]
fn a_token_with_no_child_signals_no_group() {
    // pgid 0 would be Hanger's own group, 1 and -1 far more: none may ever be signalled.
    assert!(!CancelToken::new().kill_group());
}

#[tokio::test]
async fn a_watched_group_is_reached_by_kill_group_and_cleared_on_drop() {
    let tmp = tempfile::tempdir().unwrap();
    let gpid_file = tmp.path().join("gpid");
    let p = script(
        tmp.path(),
        "fake",
        &format!("/bin/sleep 30 &\necho $! > '{g}.tmp'\nmv '{g}.tmp' '{g}'\nwait", g = gpid_file.display()),
    );
    // A long-lived child, as the agent's MCP server is: not run by `run_streaming`.
    let mut child = tokio::process::Command::new(&p).process_group(0).kill_on_drop(true).spawn().unwrap();
    let cancel = CancelToken::new();
    let guard = cancel.watch_group(child.id().unwrap() as i32);
    let gpid = read_pid(&gpid_file).await;
    assert!(cancel.kill_group(), "the watched group was not signalled");
    assert!(gone(gpid).await, "the grandchild outlived kill_group");
    child.wait().await.unwrap();
    drop(guard);
    assert!(!cancel.kill_group(), "the id was still recorded after the guard dropped");
    // Not a group: nothing is recorded, so nothing can be signalled.
    let _none = cancel.watch_group(0);
    assert!(!cancel.kill_group());
}
