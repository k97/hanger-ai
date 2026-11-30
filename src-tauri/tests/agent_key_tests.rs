//! `key_from_shell`, `resolve_key` and `key_status` against fake shells. Every value here is
//! a made-up string; no real key is read, and the fakes run with the
//! developer's environment left alone because they take nothing from it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tauri_app_lib::agent::key::{
    clear_key, key_from_shell, key_states_in_shell, key_status, resolve_key, save_key, KeySource,
};
use tauri_app_lib::agent::keystore::{KeyError, KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::run::Providers;

const QUICK: Duration = Duration::from_secs(5);

/// Whether the presence script found a non-empty `ANTHROPIC_API_KEY` in `shell`.
async fn anthropic_in_shell(shell: &Path, timeout: Duration) -> bool {
    key_states_in_shell(shell, timeout).await.iter().any(|&(p, there)| p == Provider::Anthropic && there)
}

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
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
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
    key_from_shell(&shell, Provider::Anthropic, QUICK).await;
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "-l -i -c");
}

#[tokio::test]
async fn a_hanging_shell_gives_no_key_within_the_timeout() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(tmp.path(), "fakeshell", "exec /bin/sleep 30");
    let started = Instant::now();
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, Duration::from_secs(1)).await, None);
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
    key_from_shell(&shell, Provider::Anthropic, QUICK).await;
    key_from_shell(&shell, Provider::Anthropic, QUICK).await;
    assert_eq!(std::fs::read_to_string(&runs).unwrap().lines().count(), 2);
}

#[tokio::test]
async fn an_empty_key_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(tmp.path(), "fakeshell", "printf '__HANGER_KEY_START____HANGER_KEY_END__'");
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, QUICK).await, None);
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
    // Neither the Keychain (empty) nor the shell has one, and the settings file must not stand in.
    assert!(resolve_key(&MemoryStore::default(), &shell, Provider::Anthropic, QUICK).await.is_none());
    assert!(!anthropic_in_shell(&shell, QUICK).await);
}

#[test]
fn the_agent_module_never_names_a_settings_key_source() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agent");
    let mut seen = 0;
    // Every file under src/agent/, subdirectories included (agent/wire/ is one).
    for entry in walkdir::WalkDir::new(&dir).into_iter().map(Result::unwrap).filter(|e| e.file_type().is_file()) {
        let text = std::fs::read_to_string(entry.path()).unwrap();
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
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
}

#[tokio::test]
async fn the_last_start_marker_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "printf '__HANGER_KEY_START__banner __HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__'",
    );
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
}

#[tokio::test]
async fn output_after_the_end_marker_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = script(
        tmp.path(),
        "fakeshell",
        "printf '__HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__\\nlogout noise'",
    );
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, QUICK).await.as_deref(), Some("sk-ant-test-0000"));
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
    assert!(anthropic_in_shell(&shell, QUICK).await);
    let printed = std::fs::read_to_string(&out).unwrap();
    // Forced by the per-provider presence markers: one marker per provider that has a key.
    assert_eq!(printed, "__HANGER_KEY_PRESENT__anthropic__");
    assert!(!printed.contains("sk-ant"));
}

#[tokio::test]
async fn an_unset_or_empty_key_is_not_present() {
    let tmp = tempfile::tempdir().unwrap();
    let unset = script(tmp.path(), "unset", "eval \"$4\"");
    assert!(!anthropic_in_shell(&unset, QUICK).await);
    let empty = script(tmp.path(), "empty", "ANTHROPIC_API_KEY=\nexport ANTHROPIC_API_KEY\neval \"$4\"");
    assert!(!anthropic_in_shell(&empty, QUICK).await);
    let hang = script(tmp.path(), "hang", "exec /bin/sleep 30");
    assert!(!anthropic_in_shell(&hang, Duration::from_secs(1)).await);
}

// ---- every provider ----------------------------------------------------

/// A shell that starts with no provider key in its environment, then runs `body`
/// and the script it is handed, so a developer's own keys cannot leak in.
fn clean_shell(dir: &Path, name: &str, body: &str) -> PathBuf {
    let unset = "unset ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY";
    script(dir, name, &format!("{unset}\n{body}\neval \"$4\""))
}

#[tokio::test]
async fn each_provider_reads_its_own_variable() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = clean_shell(
        tmp.path(),
        "fakeshell",
        "ANTHROPIC_API_KEY=sk-ant-test-0000 OPENAI_API_KEY=sk-test-1111 GEMINI_API_KEY=gem-test-2222\nexport ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY",
    );
    for (provider, want) in [
        (Provider::Anthropic, "sk-ant-test-0000"),
        (Provider::OpenAi, "sk-test-1111"),
        (Provider::Gemini, "gem-test-2222"),
    ] {
        assert_eq!(key_from_shell(&shell, provider, QUICK).await.as_deref(), Some(want), "{provider:?}");
    }
}

#[tokio::test]
async fn gemini_takes_the_first_non_empty_of_its_two_variables() {
    let tmp = tempfile::tempdir().unwrap();
    let only_google = clean_shell(tmp.path(), "g", "GOOGLE_API_KEY=goog-test-3333\nexport GOOGLE_API_KEY");
    assert_eq!(key_from_shell(&only_google, Provider::Gemini, QUICK).await.as_deref(), Some("goog-test-3333"));
    let both = clean_shell(tmp.path(), "b", "GEMINI_API_KEY=gem-test-2222 GOOGLE_API_KEY=goog-test-3333\nexport GEMINI_API_KEY GOOGLE_API_KEY");
    assert_eq!(key_from_shell(&both, Provider::Gemini, QUICK).await.as_deref(), Some("gem-test-2222"));
    let empty_first = clean_shell(tmp.path(), "e", "GEMINI_API_KEY= GOOGLE_API_KEY=goog-test-3333\nexport GEMINI_API_KEY GOOGLE_API_KEY");
    assert_eq!(key_from_shell(&empty_first, Provider::Gemini, QUICK).await.as_deref(), Some("goog-test-3333"));
}

#[tokio::test]
async fn a_provider_without_a_key_reads_none_even_when_another_has_one() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = clean_shell(tmp.path(), "fakeshell", "OPENAI_API_KEY=sk-test-1111\nexport OPENAI_API_KEY");
    assert_eq!(key_from_shell(&shell, Provider::Anthropic, QUICK).await, None);
    assert_eq!(key_from_shell(&shell, Provider::Gemini, QUICK).await, None);
}

#[tokio::test]
async fn the_value_script_asks_for_one_provider_only() {
    // The other providers' values never leave the shell: the script for one
    // provider does not even name the other variables.
    let tmp = tempfile::tempdir().unwrap();
    let seen = tmp.path().join("script");
    let shell = script(tmp.path(), "fakeshell", &format!("printf '%s' \"$4\" > '{}'", seen.display()));
    key_from_shell(&shell, Provider::OpenAi, QUICK).await;
    let sent = std::fs::read_to_string(&seen).unwrap();
    assert!(sent.contains("OPENAI_API_KEY"), "{sent}");
    for other in ["ANTHROPIC_API_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY"] {
        assert!(!sent.contains(other), "{sent}");
    }
}

#[tokio::test]
async fn presence_covers_every_provider_in_one_shell_and_prints_no_value() {
    let tmp = tempfile::tempdir().unwrap();
    let runs = tmp.path().join("runs");
    let out = tmp.path().join("out");
    let shell = script(
        tmp.path(),
        "fakeshell",
        &format!(
            "echo x >> '{}'\nunset ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY\nANTHROPIC_API_KEY=sk-ant-test-0000 GOOGLE_API_KEY=goog-test-3333\nexport ANTHROPIC_API_KEY GOOGLE_API_KEY\neval \"$4\" | tee '{}'",
            runs.display(),
            out.display()
        ),
    );
    let states = key_states_in_shell(&shell, QUICK).await;
    assert_eq!(states, [(Provider::Anthropic, true), (Provider::OpenAi, false), (Provider::Gemini, true)]);
    assert_eq!(std::fs::read_to_string(&runs).unwrap().lines().count(), 1, "one shell for all providers");
    let printed = std::fs::read_to_string(&out).unwrap();
    for value in ["sk-ant-test-0000", "goog-test-3333"] {
        assert!(!printed.contains(value), "{printed}");
    }
}

#[tokio::test]
async fn a_failing_or_hanging_shell_has_no_provider_present() {
    let tmp = tempfile::tempdir().unwrap();
    let none = [(Provider::Anthropic, false), (Provider::OpenAi, false), (Provider::Gemini, false)];
    let hang = script(tmp.path(), "hang", "exec /bin/sleep 30");
    assert_eq!(key_states_in_shell(&hang, Duration::from_secs(1)).await, none);
    let fail = clean_shell(tmp.path(), "fail", "OPENAI_API_KEY=sk-test-1111\nexport OPENAI_API_KEY\nexit 3");
    assert_eq!(key_states_in_shell(&fail, QUICK).await, none);
}

#[test]
fn the_keychain_source_serialises_as_keychain() {
    let wire: Vec<String> =
        [KeySource::Keychain, KeySource::Shell, KeySource::None].iter().map(|s| serde_json::to_string(s).unwrap()).collect();
    assert_eq!(wire, ["\"keychain\"", "\"shell\"", "\"none\""]);
}

// ---- resolve_key and key_status ----------------------------------------

/// A store whose every call fails, standing in for a locked or missing Keychain.
struct Broken;

impl KeyStore for Broken {
    fn get(&self, _: Provider) -> Result<Option<SecretKey>, KeyError> {
        Err(KeyError::Unavailable)
    }
    fn set(&self, _: Provider, _: &str) -> Result<(), KeyError> {
        Err(KeyError::Unavailable)
    }
    fn delete(&self, _: Provider) -> Result<(), KeyError> {
        Err(KeyError::Refused)
    }
}

fn shell_with_openai(dir: &Path) -> PathBuf {
    clean_shell(dir, "fakeshell", "OPENAI_API_KEY=sk-test-from-shell\nexport OPENAI_API_KEY")
}

#[tokio::test]
async fn the_keychain_wins_over_the_shell() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = shell_with_openai(tmp.path());
    let store = MemoryStore::default();
    store.set(Provider::OpenAi, "sk-test-from-keychain").unwrap();
    let (key, source) = resolve_key(&store, &shell, Provider::OpenAi, QUICK).await.unwrap();
    assert_eq!((key.expose(), source), ("sk-test-from-keychain", KeySource::Keychain));
}

#[tokio::test]
async fn the_shell_answers_when_the_keychain_has_nothing_or_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = shell_with_openai(tmp.path());
    for store in [&MemoryStore::default() as &dyn KeyStore, &Broken] {
        let (key, source) = resolve_key(store, &shell, Provider::OpenAi, QUICK).await.unwrap();
        assert_eq!((key.expose(), source), ("sk-test-from-shell", KeySource::Shell));
    }
}

#[tokio::test]
async fn no_key_anywhere_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = shell_with_openai(tmp.path());
    assert!(resolve_key(&MemoryStore::default(), &shell, Provider::Anthropic, QUICK).await.is_none());
    assert!(resolve_key(&Broken, &shell, Provider::Anthropic, QUICK).await.is_none());
}

#[tokio::test]
async fn key_status_asks_the_keychain_per_provider_and_the_shell_once_for_the_rest() {
    let tmp = tempfile::tempdir().unwrap();
    let runs = tmp.path().join("runs");
    let shell = script(
        tmp.path(),
        "fakeshell",
        &format!(
            "echo x >> '{}'\nunset ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY\nOPENAI_API_KEY=sk-test-from-shell\nexport OPENAI_API_KEY\neval \"$4\"",
            runs.display()
        ),
    );
    let store = MemoryStore::default();
    store.set(Provider::Anthropic, "sk-ant-test-0000").unwrap();
    let status = key_status(&store, &shell, QUICK).await;
    assert_eq!(
        status,
        [(Provider::Anthropic, KeySource::Keychain), (Provider::OpenAi, KeySource::Shell), (Provider::Gemini, KeySource::None)]
    );
    assert_eq!(std::fs::read_to_string(&runs).unwrap().lines().count(), 1);
    // Every provider in the Keychain: no shell is started at all.
    store.set(Provider::OpenAi, "sk-test-1111").unwrap();
    store.set(Provider::Gemini, "gem-test-2222").unwrap();
    let all = key_status(&store, &shell, QUICK).await;
    assert!(all.iter().all(|(_, s)| *s == KeySource::Keychain));
    assert_eq!(std::fs::read_to_string(&runs).unwrap().lines().count(), 1, "the shell was asked again");
}

#[tokio::test]
async fn a_broken_keychain_reads_as_the_shell_or_none_in_status() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = shell_with_openai(tmp.path());
    let status = key_status(&Broken, &shell, QUICK).await;
    assert_eq!(
        status,
        [(Provider::Anthropic, KeySource::None), (Provider::OpenAi, KeySource::Shell), (Provider::Gemini, KeySource::None)]
    );
}

/// A mock run (`shell_keys` off) shows a shell's key as present, so a screenshot can draw all
/// three states, but never asks the shell for a value and never uses what it has.
#[tokio::test]
async fn a_mock_run_reports_a_shell_key_present_but_never_asks_for_its_value() {
    let tmp = tempfile::tempdir().unwrap();
    let asked = tmp.path().join("asked");
    let shell = clean_shell(
        tmp.path(),
        "fakeshell",
        &format!("printf '%s\\n' \"$4\" >> '{}'\nOPENAI_API_KEY=sk-test-from-shell\nexport OPENAI_API_KEY", asked.display()),
    );
    let store = std::sync::Arc::new(MemoryStore::default());
    store.set(Provider::Anthropic, "sk-ant-test-0000").unwrap();
    let mut mock = Providers::all_at("http://127.0.0.1:1", store);
    mock.shell_keys = false;

    let status = mock.key_status(&shell, QUICK).await;
    assert_eq!(
        status,
        [(Provider::Anthropic, KeySource::Keychain), (Provider::OpenAi, KeySource::Shell), (Provider::Gemini, KeySource::None)]
    );
    // A shell key is not usable here: resolving it is none, and the shell is not asked again for it.
    assert!(mock.key(&shell, Provider::OpenAi, QUICK).await.is_none());
    assert_eq!(mock.key(&shell, Provider::Anthropic, QUICK).await.map(|(_, s)| s), Some(KeySource::Keychain));
    let scripts = std::fs::read_to_string(&asked).unwrap();
    assert_eq!(scripts.lines().count(), 1, "the shell ran for more than the presence check:\n{scripts}");
    assert!(scripts.contains("__HANGER_KEY_PRESENT__") && !scripts.contains("__HANGER_KEY_START__"), "{scripts}");

    // Control: with the shell on, the same fake shell is asked for a value, and the recorder sees it.
    let live = Providers::all_at("http://127.0.0.1:1", std::sync::Arc::new(MemoryStore::default()));
    assert_eq!(live.key(&shell, Provider::OpenAi, QUICK).await.map(|(_, s)| s), Some(KeySource::Shell));
    assert!(std::fs::read_to_string(&asked).unwrap().contains("__HANGER_KEY_START__"), "the control never asked for a value");
}

// ---- save_key and clear_key: what the commands wrap ---------------------

#[test]
fn save_key_stores_and_returns_fixed_codes() {
    let store = MemoryStore::default();
    assert_eq!(save_key(&store, "anthropic", "sk-ant-test-0000\n"), Ok(()));
    assert_eq!(store.get(Provider::Anthropic).unwrap().unwrap().expose(), "sk-ant-test-0000");
    assert_eq!(save_key(&store, "mistral", "x"), Err("unknown_provider".to_string()));
    assert_eq!(save_key(&store, "../anthropic", "x"), Err("unknown_provider".to_string()));
    assert_eq!(save_key(&store, "openai", "  "), Err("empty_key".to_string()));
    assert_eq!(save_key(&store, "openai", &"a".repeat(513)), Err("key_too_long".to_string()));
    assert_eq!(save_key(&Broken, "openai", "sk-test-1111"), Err("keychain_unavailable".to_string()));
    assert!(store.get(Provider::OpenAi).unwrap().is_none(), "a refused value stores nothing");
}

#[test]
fn clear_key_removes_and_returns_fixed_codes() {
    let store = MemoryStore::default();
    store.set(Provider::Gemini, "gem-test-2222").unwrap();
    assert_eq!(clear_key(&store, "gemini"), Ok(()));
    assert!(store.get(Provider::Gemini).unwrap().is_none());
    assert_eq!(clear_key(&store, "gemini"), Ok(()), "clearing an absent key is fine");
    assert_eq!(clear_key(&store, "nope"), Err("unknown_provider".to_string()));
    assert_eq!(clear_key(&Broken, "gemini"), Err("keychain_unavailable".to_string()));
}
