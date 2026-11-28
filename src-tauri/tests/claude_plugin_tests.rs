//! `vendor_cli::claude_plugin` against `#!/bin/sh` fakes that print the
//! fixtures in `tests/fixtures/vendor_cli/claude`. No test runs a real `claude`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri_app_lib::vendor_cli::claude_plugin::{plugins, plugins_with};
use tauri_app_lib::vendor_cli::{Cli, VendorFailure};

static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Held by every test: `plugins` reads `CLAUDE_CONFIG_DIR`, and one test sets it.
fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vendor_cli/claude").join(name)
}

/// A fake `claude` in `dir` printing the two fixtures, with the fixture home
/// rewritten to `dir/home`. `list_exit` is the exit code of `plugin list`.
fn fake(dir: &Path, list: &Path, market: &Path, list_exit: i32) -> Cli {
    let body = format!(
        "#!/bin/sh\ncase \"$2\" in\n\
         list) sed 's#/tmp/hanger-fixture-home#{home}#g' \"{list}\"; exit {list_exit};;\n\
         marketplace) sed 's#/tmp/hanger-fixture-home#{home}#g' \"{market}\";;\nesac\n",
        home = dir.join("home").display(),
        list = list.display(),
        market = market.display(),
    );
    let program = dir.join("claude");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }
}

fn home(dir: &Path) -> PathBuf {
    dir.join("home")
}

fn standard(dir: &Path) -> Cli {
    fake(dir, &fixture("plugin-list.json"), &fixture("marketplace-list.json"), 0)
}

#[tokio::test]
async fn plugins_parse_the_captured_fixture() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let got = plugins(&standard(tmp.path()), &home(tmp.path())).await.unwrap();
    assert!(got.installed);
    assert_eq!(got.count, 1);
    assert_eq!(got.plugins[0].id, "explanatory-output-style@claude-plugins-official");
    assert_eq!(got.plugins[0].version, "1.0.1");
    assert!(got.plugins[0].enabled);
}

#[tokio::test]
async fn builtin_plugins_are_left_out() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let got = plugins(&standard(tmp.path()), &home(tmp.path())).await.unwrap();
    assert!(got.plugins.iter().all(|p| !p.id.ends_with("@builtin")));
}

#[tokio::test]
async fn project_scope_rows_are_dropped() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let list = tmp.path().join("list.json");
    std::fs::write(&list, r#"[{"id":"a@m","version":"1","scope":"project","enabled":true},{"id":"b@m","version":"1","scope":"user","enabled":false}]"#).unwrap();
    let got = plugins(&fake(tmp.path(), &list, &fixture("marketplace-list-empty.json"), 0), &home(tmp.path())).await.unwrap();
    assert_eq!(got.plugins.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b@m"]);
    assert!(!got.plugins[0].enabled);
}

#[tokio::test]
async fn needs_setup_follows_has_user_config() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let list = tmp.path().join("list.json");
    std::fs::write(&list, r#"[{"id":"a@m","version":"1","scope":"user","enabled":true,"hasUserConfig":true},{"id":"b@m","version":"1","scope":"user","enabled":true}]"#).unwrap();
    let got = plugins(&fake(tmp.path(), &list, &fixture("marketplace-list-empty.json"), 0), &home(tmp.path())).await.unwrap();
    assert_eq!(got.plugins.iter().map(|p| p.needs_setup).collect::<Vec<_>>(), [true, false]);
}

#[tokio::test]
async fn hooks_file_is_set_only_when_it_exists() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let cli = standard(tmp.path());
    let install = home(tmp.path()).join(".claude/plugins/cache/claude-plugins-official/explanatory-output-style/1.0.1");
    std::fs::create_dir_all(&install).unwrap();
    assert_eq!(plugins(&cli, &home(tmp.path())).await.unwrap().plugins[0].hooks_file, None);
    std::fs::create_dir_all(install.join("hooks")).unwrap();
    std::fs::write(install.join("hooks/hooks.json"), "{}").unwrap();
    let got = plugins(&cli, &home(tmp.path())).await.unwrap();
    assert_eq!(got.plugins[0].hooks_file.as_deref(), Some(install.join("hooks/hooks.json").to_str().unwrap()));
}

#[tokio::test]
async fn cache_dir_is_set_only_when_it_exists() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let cli = standard(tmp.path());
    let config = tmp.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let before = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("CLAUDE_CONFIG_DIR", &config);
    let none = plugins(&cli, &home(tmp.path())).await.unwrap().cache_dir;
    std::fs::create_dir_all(config.join("plugins/cache")).unwrap();
    let some = plugins(&cli, &home(tmp.path())).await.unwrap().cache_dir;
    match before {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    assert_eq!(none, None);
    assert_eq!(some.as_deref(), Some(config.join("plugins/cache").to_str().unwrap()));
}

#[tokio::test]
async fn marketplaces_parse_the_captured_fixture() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let got = plugins(&standard(tmp.path()), &home(tmp.path())).await.unwrap();
    assert_eq!(got.marketplace_count, 1);
    assert_eq!(got.marketplaces[0].name, "claude-plugins-official");
    assert_eq!(got.marketplaces[0].source, "anthropics/claude-plugins-official");
}

#[tokio::test]
async fn an_empty_marketplace_list_is_empty() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let cli = fake(tmp.path(), &fixture("plugin-list.json"), &fixture("marketplace-list-empty.json"), 0);
    let got = plugins(&cli, &home(tmp.path())).await.unwrap();
    assert_eq!((got.marketplace_count, got.marketplaces.len()), (0, 0));
}

#[tokio::test]
async fn no_program_is_not_installed() {
    let _env = env_lock();
    let claude = Cli { program: None, path_env: String::new() };
    let got = plugins(&claude, Path::new("/nonexistent")).await.unwrap();
    assert!(!got.installed);
    assert_eq!((got.count, got.marketplace_count), (0, 0));
}

#[tokio::test]
async fn a_failing_list_is_an_error_not_an_empty_list() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let cli = fake(tmp.path(), &fixture("plugin-list.json"), &fixture("marketplace-list.json"), 1);
    assert_eq!(plugins_with(&cli, &home(tmp.path()), Duration::from_secs(5)).await, Err(VendorFailure::CliRefused));
}

#[tokio::test]
async fn unreadable_output_is_unparseable() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let junk = tmp.path().join("junk.json");
    std::fs::write(&junk, "not json").unwrap();
    let cli = fake(tmp.path(), &junk, &fixture("marketplace-list.json"), 0);
    assert_eq!(plugins(&cli, &home(tmp.path())).await, Err(VendorFailure::Unparseable));
}

#[tokio::test]
async fn an_unknown_field_does_not_cross() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let list = tmp.path().join("list.json");
    std::fs::write(&list, r#"[{"id":"a@m","version":"1","scope":"user","enabled":true,"secret":"x"}]"#).unwrap();
    let cli = fake(tmp.path(), &list, &fixture("marketplace-list.json"), 0);
    let got = plugins(&cli, &home(tmp.path())).await.unwrap();
    assert!(!format!("{got:?}").contains("secret"));
    assert!(!serde_json::to_string(&got).unwrap().contains("secret"));
}

#[tokio::test]
async fn a_marketplace_source_names_where_it_lives() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let cli = fake(tmp.path(), &fixture("plugin-list.json"), &fixture("marketplace-list-shapes.json"), 0);
    let got = plugins(&cli, &home(tmp.path())).await.unwrap();
    assert_eq!(got.marketplaces[0].source, "https://github.com/anthropics/claude-plugins-official.git");
    assert_eq!(got.marketplaces[1].source, "/tmp/hanger-fixture-root/local-mkt");
}
