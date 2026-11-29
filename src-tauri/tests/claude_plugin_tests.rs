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
    // The exact shape, so any field a defect lets through (the unknown one, or `scope` / `installPath` / `installLocation`) fails here.
    let json = serde_json::to_value(&got).unwrap();
    assert_eq!(
        json["plugins"],
        serde_json::json!([{ "id": "a@m", "version": "1", "enabled": true, "needs_setup": false, "hooks_file": null }])
    );
    assert_eq!(json["marketplaces"], serde_json::json!([{ "name": "claude-plugins-official", "source": "anthropics/claude-plugins-official" }]));
    let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["cache_dir", "count", "installed", "marketplace_count", "marketplaces", "plugins"]);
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

// ---- writes: install, update, enable, disable, uninstall, marketplace add and remove ----

use tauri_app_lib::mcp::switch::apply::{load_command, ReverseProgram};
use tauri_app_lib::skill_switch::ops::SkillPlaces;
use tauri_app_lib::vendor_cli::claude_plugin::{add_marketplace, change_plugin, remove_marketplace, PluginVerb};
use tauri_app_lib::vendor_cli::{can_undo, undo, UndoContext};

const ID: &str = "explanatory-output-style@claude-plugins-official";

/// A fake `claude` that logs argv to `args.log`, serves `list-out.json` and
/// `market-out.json` for the two reads, and answers each write with
/// `out-<verb>` (`out-add`, `out-remove` for marketplaces). `exit-code`, if
/// present, is the write's exit status. `market-after.json`, if present, is
/// copied over `market-out.json` when a marketplace is added.
fn writer(dir: &Path) -> Cli {
    for (name, src) in [
        ("list-out.json", "plugin-list.json"),
        ("market-out.json", "marketplace-list.json"),
        ("out-install", "install.json"),
        ("out-uninstall", "uninstall.json"),
        ("out-enable", "enable.json"),
        ("out-disable", "disable.json"),
        ("out-update", "update.json"),
        ("out-add", "marketplace-add.json"),
        ("out-remove", "marketplace-remove.json"),
    ] {
        std::fs::copy(fixture(src), dir.join(name)).unwrap();
    }
    let d = dir.display();
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> \"{d}/args.log\"\n\
         code() {{ cat \"{d}/$1\"; exit $(cat \"{d}/exit-code\" 2>/dev/null || echo 0); }}\n\
         case \"$2\" in\n\
         list) cat \"{d}/list-out.json\";;\n\
         marketplace) case \"$3\" in\n\
           list) cat \"{d}/market-out.json\";;\n\
           add) [ -f \"{d}/market-after.json\" ] && cp \"{d}/market-after.json\" \"{d}/market-out.json\"; code out-add;;\n\
           remove) code out-remove;;\n\
         esac;;\n\
         *) code \"out-$2\";;\nesac\n"
    );
    let program = dir.join("claude");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }
}

fn cmds(dir: &Path) -> PathBuf {
    dir.join("cmds")
}

fn log(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("args.log")).unwrap_or_default()
}

fn writes(dir: &Path) -> Vec<String> {
    log(dir).lines().filter(|l| !l.contains(" list ")).map(String::from).collect()
}

fn receipt(dir: &Path, id: &Option<String>) -> tauri_app_lib::mcp::switch::apply::CommandReceipt {
    load_command(&cmds(dir), id.as_deref().expect("a receipt id")).expect("receipt on disk")
}

fn argv(s: &str) -> Vec<String> {
    s.split(' ').map(String::from).collect()
}

fn ctx(claude: Cli, dir: &Path) -> UndoContext {
    UndoContext {
        gh: Cli { program: None, path_env: String::new() },
        claude,
        places: SkillPlaces::under(home(dir), &dir.join("data")),
        projects: vec![],
        receipts: cmds(dir),
    }
}

/// `list-out.json` holds `ID` at user scope, on or off, or nothing (`None`).
fn listed(dir: &Path, enabled: Option<bool>) {
    let body = match enabled {
        Some(on) => format!(r#"[{{"id":"{ID}","version":"1.0.1","scope":"user","enabled":{on}}}]"#),
        None => "[]".to_string(),
    };
    std::fs::write(dir.join("list-out.json"), body).unwrap();
}

async fn change(c: &Cli, dir: &Path, verb: PluginVerb, id: &str) -> Result<tauri_app_lib::vendor_cli::claude_plugin::PluginChange, VendorFailure> {
    change_plugin(c, &home(dir), &cmds(dir), verb, id).await
}

#[tokio::test]
async fn install_runs_the_exact_argv_and_never_yes() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    listed(tmp.path(), None);
    change(&c, tmp.path(), PluginVerb::Install, ID).await.unwrap();
    assert_eq!(writes(tmp.path()), [format!("plugin install {ID} --scope user --json")]);
    let all = log(tmp.path());
    for banned in [" -y", "--yes", "--accept-command", "--config", "configure", "--prune"] {
        assert!(!all.contains(banned), "{banned} in {all}");
    }
}

#[tokio::test]
async fn uninstall_keeps_data() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    change(&c, tmp.path(), PluginVerb::Uninstall, ID).await.unwrap();
    assert_eq!(writes(tmp.path()), [format!("plugin uninstall {ID} --scope user --keep-data --json")]);
}

#[tokio::test]
async fn enable_and_disable_and_update_run_the_exact_argv() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    for (verb, on) in [(PluginVerb::Enable, false), (PluginVerb::Disable, true), (PluginVerb::Update, true)] {
        listed(tmp.path(), Some(on));
        change(&c, tmp.path(), verb, ID).await.unwrap();
    }
    assert_eq!(
        writes(tmp.path()),
        [
            format!("plugin enable {ID} --scope user --json"),
            format!("plugin disable {ID} --scope user --json"),
            format!("plugin update {ID} --scope user --json"),
        ]
    );
}

#[tokio::test]
async fn each_verb_records_its_reverse() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    let cases = [
        (PluginVerb::Install, None, format!("plugin uninstall {ID} --scope user --keep-data --json")),
        (PluginVerb::Uninstall, Some(true), format!("plugin install {ID} --scope user --json")),
        (PluginVerb::Enable, Some(false), format!("plugin disable {ID} --scope user --json")),
        (PluginVerb::Disable, Some(true), format!("plugin enable {ID} --scope user --json")),
    ];
    for (verb, state, reverse) in cases {
        listed(tmp.path(), state);
        let got = change(&c, tmp.path(), verb, ID).await.unwrap();
        assert!(got.undoable);
        let r = receipt(tmp.path(), &got.receipt_id);
        assert_eq!(r.program, ReverseProgram::Claude);
        assert_eq!(r.reverse_args, argv(&reverse));
        assert!(r.what.starts_with("claude-code · ") && r.what.ends_with(&format!(" · {ID}")), "{}", r.what);
        assert!(!r.what.contains("--"));
    }
}

#[tokio::test]
async fn update_records_no_reverse() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("out-update"), r#"{"command":"update","outcome":"ok","pluginId":"x@y","updateOutcome":"updated","oldVersion":"1","newVersion":"2"}"#).unwrap();
    let got = change(&c, tmp.path(), PluginVerb::Update, ID).await.unwrap();
    assert!(!got.undoable);
    let r = receipt(tmp.path(), &got.receipt_id);
    assert!(r.reverse_args.is_empty());
    assert!(!can_undo(&r));
}

#[tokio::test]
async fn an_unchanged_update_records_nothing() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    let got = change(&c, tmp.path(), PluginVerb::Update, ID).await.unwrap(); // the fixture says up_to_date
    assert_eq!((got.receipt_id, got.undoable), (None, false));
}

#[tokio::test]
async fn the_reply_rereads_the_plugins() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    let got = change(&c, tmp.path(), PluginVerb::Disable, ID).await.unwrap();
    assert_eq!(got.plugins.count, 1);
    assert_eq!(got.plugins.plugins[0].id, ID);
}

#[tokio::test]
async fn a_project_scope_plugin_is_refused() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("list-out.json"), r#"[{"id":"a@m","version":"1","scope":"project","enabled":true}]"#).unwrap();
    assert_eq!(change(&c, tmp.path(), PluginVerb::Disable, "a@m").await.unwrap_err(), VendorFailure::NotUserScope);
    assert!(writes(tmp.path()).is_empty());
}

#[tokio::test]
async fn a_dash_id_is_refused_without_spawning() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    for bad in ["-x@m", "a@-m", "a@m;x", "noat", "a@m b", "", "@m", "a@", "a@b@c", "../x@m"] {
        assert_eq!(change(&c, tmp.path(), PluginVerb::Install, bad).await.unwrap_err(), VendorFailure::RefusedValue, "{bad:?}");
    }
    assert!(!tmp.path().join("args.log").exists());
    assert!(!cmds(tmp.path()).exists());
}

#[tokio::test]
async fn a_refused_install_is_cli_refused() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    listed(tmp.path(), None);
    let line = r#"{"command":"install","outcome":"error","shownCommand":"claude plugin install x --secret-token abc","message":"SECRET-TEXT"}"#;
    std::fs::write(tmp.path().join("out-install"), line).unwrap();
    std::fs::write(tmp.path().join("exit-code"), "1").unwrap();
    assert_eq!(change(&c, tmp.path(), PluginVerb::Install, ID).await.unwrap_err(), VendorFailure::CliRefused);
    // Exit 0 with an outcome that is not "ok" is a refusal too.
    std::fs::write(tmp.path().join("exit-code"), "0").unwrap();
    assert_eq!(change(&c, tmp.path(), PluginVerb::Install, ID).await.unwrap_err(), VendorFailure::CliRefused);
    // Each signal refuses alone: an ok outcome that still carries `shownCommand`, and an error outcome without one.
    for line in [
        r#"{"command":"install","outcome":"ok","shownCommand":"claude plugin install x"}"#,
        r#"{"command":"install","outcome":"error","message":"no"}"#,
    ] {
        std::fs::write(tmp.path().join("out-install"), line).unwrap();
        assert_eq!(change(&c, tmp.path(), PluginVerb::Install, ID).await.unwrap_err(), VendorFailure::CliRefused, "{line}");
    }
    assert_eq!(std::fs::read_dir(cmds(tmp.path())).unwrap().count(), 0);
}

#[tokio::test]
async fn a_result_that_is_not_json_is_unparseable() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    listed(tmp.path(), Some(false));
    std::fs::write(tmp.path().join("out-enable"), "done").unwrap();
    assert_eq!(change(&c, tmp.path(), PluginVerb::Enable, ID).await.unwrap_err(), VendorFailure::Unparseable);
}

#[tokio::test]
async fn remove_refuses_a_marketplace_in_use() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    assert_eq!(remove_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "claude-plugins-official").await.unwrap_err(), VendorFailure::MarketplaceInUse);
    assert!(writes(tmp.path()).is_empty());
    // Only `@<name>` marks a plugin as from this marketplace: an id that merely ends in the name is another one.
    std::fs::write(tmp.path().join("list-out.json"), r#"[{"id":"a@myofficial","version":"1","scope":"user","enabled":true}]"#).unwrap();
    remove_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "official").await.unwrap();
    assert_eq!(writes(tmp.path()), ["plugin marketplace remove official --scope user --json"]);
}

#[tokio::test]
async fn add_records_only_the_marketplace_that_was_not_there_before() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    // `market-out.json` already lists claude-plugins-official; the add brings local-mkt.
    std::fs::copy(fixture("marketplace-list-shapes.json"), tmp.path().join("market-after.json")).unwrap();
    let got = add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "o/r").await.unwrap();
    assert_eq!(receipt(tmp.path(), &got.receipt_id).reverse_args, argv("plugin marketplace remove local-mkt --scope user --json"));
}

#[tokio::test]
async fn add_finds_the_new_marketplace_by_list_difference() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("market-out.json"), "[]").unwrap();
    std::fs::copy(fixture("marketplace-list.json"), tmp.path().join("market-after.json")).unwrap();
    // The result line names another marketplace; the list difference wins.
    std::fs::write(tmp.path().join("out-add"), r#"{"command":"marketplace-add","outcome":"ok","marketplace":"something-else","message":"m"}"#).unwrap();
    let got = add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "anthropics/claude-plugins-official").await.unwrap();
    assert_eq!(writes(tmp.path()), ["plugin marketplace add anthropics/claude-plugins-official --scope user --json"]);
    let r = receipt(tmp.path(), &got.receipt_id);
    assert_eq!(r.reverse_args, argv("plugin marketplace remove claude-plugins-official --scope user --json"));
    assert_eq!(got.plugins.marketplace_count, 1);
}

#[tokio::test]
async fn add_refuses_a_source_that_is_not_a_repo_or_https_url() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    for bad in ["-x", "/tmp/dir", "http://x/y", "git@github.com:a/b", "a/b/c", "https://x y", ""] {
        assert_eq!(add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), bad).await.unwrap_err(), VendorFailure::RefusedValue, "{bad:?}");
    }
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn remove_records_an_add_of_the_listed_source() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("list-out.json"), "[]").unwrap();
    let got = remove_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "claude-plugins-official").await.unwrap();
    assert_eq!(writes(tmp.path()), ["plugin marketplace remove claude-plugins-official --scope user --json"]);
    let r = receipt(tmp.path(), &got.receipt_id);
    assert_eq!(r.reverse_args, argv("plugin marketplace add anthropics/claude-plugins-official --scope user --json"));
}

#[tokio::test]
async fn remove_of_a_directory_marketplace_has_no_reverse() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("list-out.json"), "[]").unwrap();
    std::fs::copy(fixture("marketplace-list-shapes.json"), tmp.path().join("market-out.json")).unwrap();
    let got = remove_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "local-mkt").await.unwrap();
    assert!(!got.undoable);
    assert!(receipt(tmp.path(), &got.receipt_id).reverse_args.is_empty());
    // A git marketplace's https URL is a valid add source.
    let got = remove_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "claude-plugins-official").await.unwrap();
    assert_eq!(
        receipt(tmp.path(), &got.receipt_id).reverse_args,
        argv("plugin marketplace add https://github.com/anthropics/claude-plugins-official.git --scope user --json")
    );
}

#[tokio::test]
async fn undo_of_an_install_uninstalls() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    listed(tmp.path(), None);
    let got = change(&c, tmp.path(), PluginVerb::Install, ID).await.unwrap();
    let r = receipt(tmp.path(), &got.receipt_id);
    let reply = undo(&r, &ctx(c, tmp.path())).await.unwrap();
    assert_eq!(writes(tmp.path()).last().unwrap(), &format!("plugin uninstall {ID} --scope user --keep-data --json"));
    let mirror = receipt(tmp.path(), &reply.receipt_id);
    assert_eq!(mirror.reverse_args, argv(&format!("plugin install {ID} --scope user --json")));
}

#[tokio::test]
async fn undo_of_a_disable_enables_and_records_its_mirror() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    let got = change(&c, tmp.path(), PluginVerb::Disable, ID).await.unwrap();
    let r = receipt(tmp.path(), &got.receipt_id);
    let reply = undo(&r, &ctx(c, tmp.path())).await.unwrap();
    assert_eq!(writes(tmp.path()).last().unwrap(), &format!("plugin enable {ID} --scope user --json"));
    let mirror = receipt(tmp.path(), &reply.receipt_id);
    assert_eq!(mirror.reverse_args, argv(&format!("plugin disable {ID} --scope user --json")));
    assert!(can_undo(&mirror));
}

#[tokio::test]
async fn undo_of_an_add_removes_it_and_records_the_add_back() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("list-out.json"), "[]").unwrap();
    let r = claude_receipt(&["plugin", "marketplace", "remove", "claude-plugins-official", "--scope", "user", "--json"]);
    let reply = undo(&r, &ctx(c, tmp.path())).await.unwrap();
    let mirror = receipt(tmp.path(), &reply.receipt_id);
    assert_eq!(mirror.reverse_args, argv("plugin marketplace add anthropics/claude-plugins-official --scope user --json"));
}

fn claude_receipt(reverse: &[&str]) -> tauri_app_lib::mcp::switch::apply::CommandReceipt {
    tauri_app_lib::mcp::switch::apply::CommandReceipt {
        id: format!("cmd:{}", uuid::Uuid::new_v4()),
        at_ms: 1,
        what: "claude-code · x · y".into(),
        program: ReverseProgram::Claude,
        reverse_args: reverse.iter().map(|s| s.to_string()).collect(),
        reverse_stdin_stash: None,
    }
}

#[tokio::test]
async fn can_undo_agrees_with_undo_for_every_claude_shape() {
    let _env = env_lock();
    let accepted: Vec<Vec<&str>> = vec![
        vec!["plugin", "install", ID, "--scope", "user", "--json"],
        vec!["plugin", "uninstall", ID, "--scope", "user", "--keep-data", "--json"],
        vec!["plugin", "enable", ID, "--scope", "user", "--json"],
        vec!["plugin", "disable", ID, "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "add", "owner/repo", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "add", "https://example.com/x.git", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "remove", "some-market", "--scope", "user", "--json"],
    ];
    let refused: Vec<Vec<&str>> = vec![
        vec!["plugin", "update", ID, "--scope", "user", "--json"],
        vec!["plugin", "install", ID],
        vec!["plugin", "install", ID, "--scope", "project", "--json"],
        vec!["plugin", "install", ID, "--scope", "user", "--json", "-y"],
        vec!["plugin", "install", "-x@m", "--scope", "user", "--json"],
        vec!["plugin", "install", "a@m;rm", "--scope", "user", "--json"],
        vec!["plugin", "uninstall", ID, "--scope", "user", "--json"],
        vec!["plugin", "uninstall", ID, "--scope", "user", "--prune", "--json"],
        vec!["plugin", "marketplace", "add", "/tmp/dir", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "add", "http://x/y", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "add", "--evil", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "remove", "bad name", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "remove", "-m", "--scope", "user", "--json"],
        vec!["plugin", "marketplace", "update", "m", "--scope", "user", "--json"],
        vec!["plugin", "configure", ID],
        vec!["config", "set"],
    ];
    for shape in &accepted {
        assert!(can_undo(&claude_receipt(shape)), "{shape:?}");
    }
    for shape in &refused {
        let tmp = tempfile::tempdir().unwrap();
        let r = claude_receipt(shape);
        assert!(!can_undo(&r), "{shape:?}");
        assert_eq!(undo(&r, &ctx(writer(tmp.path()), tmp.path())).await.unwrap_err(), VendorFailure::RefusedValue, "{shape:?}");
        assert!(!tmp.path().join("args.log").exists(), "{shape:?} spawned");
    }
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(undo(&claude_receipt(&[]), &ctx(writer(tmp.path()), tmp.path())).await.unwrap_err(), VendorFailure::NotUndoable);
}

#[tokio::test]
async fn an_mcp_claude_receipt_stays_not_undoable() {
    // Intent: the Claude MCP reverse arrives with P3's `vendor::claude_reverse`, not here.
    let tmp = tempfile::tempdir().unwrap();
    let r = claude_receipt(&["mcp", "add-json", "github", "-", "--scope", "user"]);
    assert!(!can_undo(&r));
    assert_eq!(undo(&r, &ctx(writer(tmp.path()), tmp.path())).await.unwrap_err(), VendorFailure::NotUndoable);
    assert!(!tmp.path().join("args.log").exists());
}

// ---- fix round 1 ----

/// `plugin list` / `marketplace list` fail once `fail-reads` exists.
fn fail_reads_after_write(dir: &Path) {
    let p = dir.join("claude");
    let body = std::fs::read_to_string(&p).unwrap();
    // A read that follows a write (the log already holds one) exits 1.
    let guard = format!(
        "if [ \"$2\" = list ] || [ \"$3\" = list ]; then grep -qE 'plugin (install|marketplace add)' \"{d}/args.log\" && exit 1; fi\n",
        d = dir.display()
    );
    std::fs::write(&p, body.replacen("case \"$2\" in", &format!("{guard}case \"$2\" in"), 1)).unwrap();
}

fn receipt_count(dir: &Path) -> usize {
    std::fs::read_dir(cmds(dir)).map(|d| d.count()).unwrap_or(0)
}

#[tokio::test]
async fn an_add_whose_after_list_fails_still_keeps_its_receipt() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("market-out.json"), "[]").unwrap();
    fail_reads_after_write(tmp.path());
    let err = add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "o/r").await.unwrap_err();
    assert_eq!(err, VendorFailure::CliRefused);
    assert_eq!(receipt_count(tmp.path()), 1);
    let r = std::fs::read_dir(cmds(tmp.path())).unwrap().next().unwrap().unwrap().path();
    let r: tauri_app_lib::mcp::switch::apply::CommandReceipt = serde_json::from_slice(&std::fs::read(r).unwrap()).unwrap();
    assert!(r.reverse_args.is_empty());
}

#[tokio::test]
async fn an_install_whose_reread_fails_still_keeps_its_receipt() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    listed(tmp.path(), None);
    fail_reads_after_write(tmp.path());
    assert!(change(&c, tmp.path(), PluginVerb::Install, ID).await.is_err());
    assert_eq!(receipt_count(tmp.path()), 1);
}

#[tokio::test]
async fn a_source_with_credentials_is_refused() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    for bad in ["https://u:t@github.com/o/r.git", "https://t@github.com/o/r.git"] {
        assert_eq!(add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), bad).await.unwrap_err(), VendorFailure::RefusedValue);
        assert!(!can_undo(&claude_receipt(&["plugin", "marketplace", "add", bad, "--scope", "user", "--json"])));
    }
    assert!(!tmp.path().join("args.log").exists());
    assert_eq!(receipt_count(tmp.path()), 0);
    // An @ after the authority is a path, not a credential.
    assert!(can_undo(&claude_receipt(&["plugin", "marketplace", "add", "https://github.com/o/r@v1", "--scope", "user", "--json"])));
}

#[tokio::test]
async fn a_refused_undo_is_cli_refused_and_records_no_mirror() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("exit-code"), "1").unwrap();
    let r = claude_receipt(&["plugin", "disable", ID, "--scope", "user", "--json"]);
    assert_eq!(undo(&r, &ctx(c, tmp.path())).await.unwrap_err(), VendorFailure::CliRefused);
    assert_eq!(receipt_count(tmp.path()), 0);
}

// ---- final review: R38 to R42 ----

#[tokio::test]
async fn installing_a_listed_plugin_is_already_there_and_runs_nothing() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path()); // the fixture lists ID at user scope
    assert_eq!(change(&c, tmp.path(), PluginVerb::Install, ID).await.unwrap_err(), VendorFailure::AlreadyThere);
    assert!(writes(tmp.path()).is_empty());
    assert_eq!(receipt_count(tmp.path()), 0);
}

#[tokio::test]
async fn a_plugin_already_in_the_asked_state_runs_nothing_and_records_nothing() {
    let _env = env_lock();
    for (verb, on) in [(PluginVerb::Enable, true), (PluginVerb::Disable, false)] {
        let tmp = tempfile::tempdir().unwrap();
        let c = writer(tmp.path());
        listed(tmp.path(), Some(on));
        let got = change(&c, tmp.path(), verb, ID).await.unwrap();
        assert_eq!((got.receipt_id, got.undoable, got.changed), (None, false, false));
        assert_eq!(got.plugins.count, 1);
        assert!(writes(tmp.path()).is_empty());
        assert_eq!(receipt_count(tmp.path()), 0);
    }
}

#[tokio::test]
async fn changed_is_false_only_for_an_update_that_found_nothing_and_a_no_op() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    assert!(!change(&c, tmp.path(), PluginVerb::Update, ID).await.unwrap().changed); // update.json is up_to_date
    std::fs::write(tmp.path().join("out-update"), r#"{"command":"update","outcome":"ok","pluginId":"x@y","updateOutcome":"updated"}"#).unwrap();
    assert!(change(&c, tmp.path(), PluginVerb::Update, ID).await.unwrap().changed);
    assert!(change(&c, tmp.path(), PluginVerb::Disable, ID).await.unwrap().changed);
}

#[tokio::test]
async fn a_git_marketplace_url_crosses_without_its_credentials() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let row = r#"[{"name":"m","source":"git","url":"https://user:token@example.com/x/y.git"},{"name":"n","source":"git","url":"https://example.com/a@b/c.git"}]"#;
    std::fs::write(tmp.path().join("market.json"), row).unwrap();
    let cli = fake(tmp.path(), &fixture("plugin-list.json"), &tmp.path().join("market.json"), 0);
    let got = plugins(&cli, &home(tmp.path())).await.unwrap();
    assert_eq!(got.marketplaces[0].source, "https://example.com/x/y.git");
    assert_eq!(got.marketplaces[1].source, "https://example.com/a@b/c.git");
}

#[tokio::test]
async fn an_add_receipt_names_the_new_marketplace_when_the_list_shows_it() {
    let _env = env_lock();
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    std::fs::write(tmp.path().join("market-out.json"), "[]").unwrap();
    std::fs::copy(fixture("marketplace-list.json"), tmp.path().join("market-after.json")).unwrap();
    let got = add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "o/r").await.unwrap();
    assert_eq!(receipt(tmp.path(), &got.receipt_id).what, "claude-code · marketplace-add · claude-plugins-official");
    // No difference to read (already listed): the source names it.
    let tmp = tempfile::tempdir().unwrap();
    let c = writer(tmp.path());
    let got = add_marketplace(&c, &home(tmp.path()), &cmds(tmp.path()), "o/r").await.unwrap();
    assert_eq!(receipt(tmp.path(), &got.receipt_id).what, "claude-code · marketplace-add · o/r");
}

/// T44. A fake `claude` that keeps the plugin's state in a file. Its `disable`
/// logs, drops `started`, and holds until `release` exists before it flips the
/// state, so a second writer can arrive while the first is mid-write.
fn holding_disable(dir: &Path) -> Cli {
    std::fs::write(dir.join("market-out.json"), "[]").unwrap();
    std::fs::copy(fixture("disable.json"), dir.join("out-disable")).unwrap();
    let d = dir.display();
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> \"{d}/args.log\"\n\
         row() {{ echo \"[{{\\\"id\\\":\\\"{ID}\\\",\\\"version\\\":\\\"1.0.1\\\",\\\"scope\\\":\\\"user\\\",\\\"enabled\\\":$1}}]\"; }}\n\
         case \"$2\" in\n\
         list) if [ -f \"{d}/disabled\" ]; then row false; else row true; fi;;\n\
         marketplace) cat \"{d}/market-out.json\";;\n\
         disable) touch \"{d}/started\"; n=0; while [ ! -f \"{d}/release\" ] && [ $n -lt 200 ]; do sleep 0.05; n=$((n+1)); done; touch \"{d}/disabled\"; cat \"{d}/out-disable\";;\n\
         esac\n"
    );
    let program = dir.join("claude");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }
}

/// Two writers ask for the same disable. The second arrives while the first
/// is mid-write, so its already-off check must wait for the write lock and
/// then see the first's result: no second `disable`, no receipt for a change
/// Hanger did not make.
#[tokio::test]
async fn a_second_writer_checks_the_plugin_only_after_the_first_has_written() {
    let _env = env_lock();
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("CLAUDE")) {
        std::env::remove_var(name);
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let c = holding_disable(dir);
    let waits_for = |file: &'static str| async move {
        for _ in 0..200 {
            if dir.join(file).exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{file} never appeared");
    };
    let (first, second, _) = tokio::join!(
        change(&c, dir, PluginVerb::Disable, ID),
        async {
            waits_for("started").await;
            change(&c, dir, PluginVerb::Disable, ID).await
        },
        async {
            waits_for("started").await;
            // Long enough for a second writer that does not wait to have read the list.
            tokio::time::sleep(Duration::from_millis(400)).await;
            std::fs::write(dir.join("release"), "").unwrap();
        }
    );
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!(writes(dir), [format!("plugin disable {ID} --scope user --json")], "one disable ran");
    assert!(first.changed && first.receipt_id.is_some());
    assert!(!second.changed && second.receipt_id.is_none(), "the second found the plugin already off");
}
