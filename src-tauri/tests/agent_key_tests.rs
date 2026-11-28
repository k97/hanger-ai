//! `key_from_shell` and `spawn_auth` against fake shells. Every value here is
//! a made-up string; no real key is read, and the fakes run with the
//! developer's environment left alone because they take nothing from it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tauri_app_lib::agent::key::{key_from_shell, spawn_auth, KeySource};

const QUICK: Duration = Duration::from_secs(5);

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[tokio::test]
async fn a_key_set_in_zshrc_behind_a_banner_is_read() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "printf 'Welcome\\n__HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__'",
    );
    assert_eq!(key_from_shell(&shell, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
}

#[tokio::test]
async fn the_key_shell_is_asked_as_login_and_interactive() {
    let tmp = tempfile::tempdir().unwrap();
    let seen = tmp.path().join("argv");
    let shell = script(
        tmp.path(),
        "fakeshell",
        &format!("printf '%s %s %s' \"$1\" \"$2\" \"$3\" > '{}'", seen.display()),
    );
    key_from_shell(&shell, QUICK).await;
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "-l -i -c");
}

#[tokio::test]
async fn a_hanging_shell_gives_no_key_within_the_timeout() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(tmp.path(), "fakeshell", "exec /bin/sleep 30");
    let started = Instant::now();
    assert_eq!(key_from_shell(&shell, Duration::from_secs(1)).await, None);
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn the_key_is_never_cached() {
    let tmp = tempfile::tempdir().unwrap();
    let runs = tmp.path().join("runs");
    let shell = script(
        tmp.path(),
        "fakeshell",
        &format!(
            "echo x >> '{}'\nprintf '__HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__'",
            runs.display()
        ),
    );
    key_from_shell(&shell, QUICK).await;
    key_from_shell(&shell, QUICK).await;
    assert_eq!(std::fs::read_to_string(&runs).unwrap().lines().count(), 2);
}

#[tokio::test]
async fn an_empty_key_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(tmp.path(), "fakeshell", "printf '__HANGER_KEY_START____HANGER_KEY_END__'");
    assert_eq!(key_from_shell(&shell, QUICK).await, None);
}

#[tokio::test]
async fn no_key_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(tmp.path(), "fakeshell", "true");
    let (source, auth) = spawn_auth(&shell, QUICK).await;
    assert_eq!(source, KeySource::None);
    assert!(auth.is_none());
}

#[tokio::test]
async fn a_key_in_the_shell_is_shell_sourced_and_passed_as_the_env() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "printf '__HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__'",
    );
    let (source, auth) = spawn_auth(&shell, QUICK).await;
    assert_eq!(source, KeySource::Shell);
    assert_eq!(auth.unwrap().env(), ("ANTHROPIC_API_KEY", "sk-ant-test-0000"));
}

#[tokio::test]
async fn settings_are_never_read_for_a_key() {
    let tmp = tempfile::tempdir().unwrap();
    let claude = tmp.path().join(".claude");
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::write(
        claude.join("settings.json"),
        r#"{"apiKeyHelper":"echo sk-ant-test-1111","env":{"ANTHROPIC_API_KEY":"sk-ant-test-2222"}}"#,
    )
    .unwrap();
    let shell = script(tmp.path(), "fakeshell", "true");
    let (source, auth) = spawn_auth(&shell, QUICK).await;
    assert_eq!(source, KeySource::None);
    assert!(auth.is_none());
}
