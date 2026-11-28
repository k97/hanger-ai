//! `key_from_shell` and `spawn_auth` against fake shells. Every value here is
//! a made-up string; no real key is read, and the fakes run with the
//! developer's environment left alone because they take nothing from it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tauri_app_lib::agent::key::{key_from_shell, key_source_in_shell, spawn_auth, KeySource};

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

/// Tests in this file share one process environment; whoever edits HOME or
/// CLAUDE_CONFIG_DIR holds this for the whole test.
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct EnvRestore(Vec<(&'static str, Option<std::ffi::OsString>)>);

impl EnvRestore {
    fn set(vars: &[(&'static str, &Path)]) -> Self {
        let saved = vars.iter().map(|(k, _)| (*k, std::env::var_os(k))).collect();
        for (k, v) in vars {
            // SAFETY: ENV_LOCK serialises every test that touches these.
            unsafe { std::env::set_var(k, v) };
        }
        Self(saved)
    }
}

impl Drop for EnvRestore {
    fn drop(&mut self) {
        for (k, v) in &self.0 {
            // SAFETY: as in `set`.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
    }
}

#[tokio::test]
async fn settings_are_never_read_for_a_key() {
    let _lock = ENV_LOCK.lock().await;
    let tmp = tempfile::tempdir().unwrap();
    let claude = tmp.path().join(".claude");
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::write(
        claude.join("settings.json"),
        r#"{"apiKeyHelper":"echo sk-ant-test-1111","env":{"ANTHROPIC_API_KEY":"sk-ant-test-2222"}}"#,
    )
    .unwrap();
    let _env = EnvRestore::set(&[("HOME", tmp.path()), ("CLAUDE_CONFIG_DIR", &claude)]);
    let shell = script(tmp.path(), "fakeshell", "true");
    let (source, auth) = spawn_auth(&shell, QUICK).await;
    assert_eq!(source, KeySource::None);
    assert!(auth.is_none());
}

#[test]
fn the_agent_module_never_names_a_settings_key_source() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agent");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        seen += 1;
        for token in ["apiKeyHelper", "settings.json"] {
            assert!(!text.contains(token), "src/agent mentions {token}");
        }
    }
    assert!(seen >= 2, "the guard read {seen} files");
}

#[tokio::test]
async fn the_real_script_reads_anthropic_api_key_from_the_shells_environment() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "ANTHROPIC_API_KEY=sk-ant-test-0000\nexport ANTHROPIC_API_KEY\neval \"$4\"",
    );
    assert_eq!(key_from_shell(&shell, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
}

#[tokio::test]
async fn the_last_start_marker_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "printf '__HANGER_KEY_START__banner __HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__'",
    );
    assert_eq!(key_from_shell(&shell, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
}

#[tokio::test]
async fn output_after_the_end_marker_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "printf '__HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__\\nlogout noise'",
    );
    assert_eq!(key_from_shell(&shell, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
}

#[tokio::test]
async fn the_presence_script_prints_a_marker_and_never_the_value() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("out");
    let shell = script(
        tmp.path(),
        "fakeshell",
        &format!("ANTHROPIC_API_KEY=sk-ant-test-0000\nexport ANTHROPIC_API_KEY\neval \"$4\" | tee '{}'", out.display()),
    );
    assert_eq!(key_source_in_shell(&shell, QUICK).await, KeySource::Shell);
    let printed = std::fs::read_to_string(&out).unwrap();
    assert_eq!(printed, "__HANGER_KEY_PRESENT__");
    assert!(!printed.contains("sk-ant"));
}

#[tokio::test]
async fn an_unset_or_empty_key_is_not_present() {
    let tmp = tempfile::tempdir().unwrap();
    let unset = script(tmp.path(), "unset", "eval \"$4\"");
    assert_eq!(key_source_in_shell(&unset, QUICK).await, KeySource::None);
    let empty = script(tmp.path(), "empty", "ANTHROPIC_API_KEY=\nexport ANTHROPIC_API_KEY\neval \"$4\"");
    assert_eq!(key_source_in_shell(&empty, QUICK).await, KeySource::None);
    let hang = script(tmp.path(), "hang", "exec /bin/sleep 30");
    assert_eq!(key_source_in_shell(&hang, Duration::from_secs(1)).await, KeySource::None);
}
