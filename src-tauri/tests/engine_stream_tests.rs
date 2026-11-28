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

#[tokio::test]
async fn dropping_the_run_kills_the_child() {
    let tmp = tempfile::tempdir().unwrap();
    let pid_file = tmp.path().join("pid");
    let p = script(tmp.path(), "fake", &format!("echo $$ > '{}'\necho up\nexec /bin/sleep 30", pid_file.display()));
    let run = run_streaming(&p, &[], None, &[], tmp.path(), LONG, CancelToken::new(), |_| {});
    // The future is dropped when the timeout fires, as an app exit would drop it.
    let _ = tokio::time::timeout(Duration::from_millis(800), run).await;
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while is_alive(pid) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!is_alive(pid), "the child outlived the dropped run");
}
