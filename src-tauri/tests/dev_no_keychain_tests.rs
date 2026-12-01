//! A dev build is ad-hoc signed under a new code identity on every rebuild, so
//! macOS asks "tauri-app wants to access the Keychain" each time the Ask chat
//! looks up a provider key. `HANGER_DEV_NO_KEYCHAIN=1` in a debug build swaps
//! the Keychain for a store that holds nothing, so the lookup falls through to
//! the login shell exactly as it does when no item is saved. A release build
//! never reads the variable. Every value here is made up; no Keychain is built.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use tauri_app_lib::agent::key::{clear_key, key_status, resolve_key, save_key, KeySource};
use tauri_app_lib::agent::keystore::{KeyError, KeyStore, NoKeychain, Provider};
use tauri_app_lib::dev_icon::skip_keychain;

const OVERRIDE: &str = "HANGER_DEV_NO_KEYCHAIN";
const QUICK: Duration = Duration::from_secs(5);

#[test]
fn only_a_dev_build_with_the_override_skips_the_keychain() {
    assert!(skip_keychain(true, true), "dev with HANGER_DEV_NO_KEYCHAIN=1 skips");
    assert!(!skip_keychain(true, false), "dev without the override keeps today's behaviour");
    assert!(!skip_keychain(false, false), "release uses the Keychain");
    assert!(!skip_keychain(false, true), "release uses the Keychain whatever the override says");
}

#[test]
fn the_skipped_store_holds_nothing_and_refuses_every_write_honestly() {
    let s = NoKeychain;
    for p in Provider::ALL {
        assert!(s.get(p).unwrap().is_none(), "{p:?}: a lookup reads as no item");
        // Not Ok: a person who types a key into Settings must be told it was not saved.
        assert_eq!(s.set(p, "sk-test-0000").map(|_| ()), Err(KeyError::Unavailable), "{p:?}");
        assert_eq!(s.delete(p), Err(KeyError::Unavailable), "{p:?}");
        assert!(s.get(p).unwrap().is_none(), "{p:?}: a refused write stored nothing");
    }
}

#[test]
fn the_commands_answer_with_the_existing_fixed_code_and_never_the_value() {
    assert_eq!(save_key(&NoKeychain, "openai", "sk-test-1111"), Err("keychain_unavailable".to_string()));
    assert_eq!(clear_key(&NoKeychain, "openai"), Err("keychain_unavailable".to_string()));
    // Input checks still run first, so a bad request is told what is wrong with it.
    assert_eq!(save_key(&NoKeychain, "nobody", "sk-test-1111"), Err("unknown_provider".to_string()));
}

/// A fake login shell that exports `exports` and then runs the script it was given.
fn shell_exporting(dir: &Path, exports: &str) -> std::path::PathBuf {
    let path = dir.join("fakeshell");
    let body = format!("#!/bin/sh\nunset ANTHROPIC_API_KEY OPENAI_API_KEY GEMINI_API_KEY GOOGLE_API_KEY\n{exports}\neval \"$4\"\n");
    std::fs::write(&path, body).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[tokio::test]
async fn with_the_keychain_skipped_a_shell_key_is_the_source_and_without_one_there_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    let with_key = shell_exporting(tmp.path(), "GEMINI_API_KEY=gem-test-5555\nexport GEMINI_API_KEY");
    assert_eq!(
        key_status(&NoKeychain, &with_key, QUICK).await,
        [(Provider::Anthropic, KeySource::None), (Provider::OpenAi, KeySource::None), (Provider::Gemini, KeySource::Shell)]
    );
    let (key, source) = resolve_key(&NoKeychain, &with_key, Provider::Gemini, QUICK).await.expect("the shell's key");
    assert_eq!((key.expose(), source), ("gem-test-5555", KeySource::Shell));

    let without = shell_exporting(tmp.path(), "true");
    assert!(key_status(&NoKeychain, &without, QUICK).await.iter().all(|&(_, s)| s == KeySource::None));
    assert!(resolve_key(&NoKeychain, &without, Provider::Gemini, QUICK).await.is_none());
}

// ---- the override is read in one debug-only item -------------------------

/// Every non-comment line of `src/` that names `OVERRIDE`, with the attributes
/// and signature of the item holding it.
fn items_naming_override() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).into_iter().map(Result::unwrap) {
        if !entry.file_type().is_file() || entry.path().extension().map_or(true, |e| e != "rs") {
            continue;
        }
        let lines: Vec<String> = std::fs::read_to_string(entry.path()).unwrap().lines().map(str::to_string).collect();
        for (i, line) in lines.iter().enumerate() {
            if !line.contains(OVERRIDE) || line.trim_start().starts_with("//") {
                continue;
            }
            let fn_at = (0..=i).rev().find(|&j| lines[j].trim_start().starts_with("fn ")).expect("not inside a function");
            let mut top = fn_at;
            while top > 0 && (lines[top - 1].trim_start().starts_with("#[") || lines[top - 1].trim_start().starts_with("//")) {
                top -= 1;
            }
            found.push((entry.path().display().to_string(), lines[top..=fn_at].join("\n")));
        }
    }
    found
}

fn is_debug_only(header: &str) -> bool {
    header.lines().any(|l| l.trim() == "#[cfg(debug_assertions)]")
}

#[test]
fn the_override_is_named_once_and_only_in_a_debug_build_item() {
    let found = items_naming_override();
    assert_eq!(found.len(), 1, "the variable must be named in one place: {found:?}");
    let (file, header) = &found[0];
    assert!(file.ends_with("lib.rs"), "{file}");
    assert!(is_debug_only(header), "the item that reads {OVERRIDE} is not debug-only, so a release build would read it:\n{header}");
    // The check can fail: the same item bare, behind `not(...)`, or behind another cfg is refused.
    for planted in ["fn read() {", "#[cfg(not(debug_assertions))]\nfn read() {", "#[cfg(test)]\nfn read() {"] {
        assert!(!is_debug_only(planted), "{planted}");
    }
    assert!(is_debug_only("#[cfg(debug_assertions)]\nfn read() {"));
}

#[test]
fn the_release_twin_reads_nothing_and_key_store_asks_only_through_the_decision() {
    let lib = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    let twin = "#[cfg(not(debug_assertions))]\nfn dev_no_keychain_override() -> bool {\n    false\n}";
    assert!(lib.contains(twin), "the release build's override must be a constant false");
    let start = lib.find("fn key_store()").expect("key_store in lib.rs");
    let body = &lib[start..start + lib[start..].find("\n}\n").unwrap()];
    assert!(
        body.contains("dev_icon::skip_keychain(cfg!(debug_assertions), dev_no_keychain_override())"),
        "key_store must choose the skipped store through the decision function:\n{body}"
    );
    assert_eq!(body.matches("NoKeychain").count(), 1, "one construction site for the skipped store:\n{body}");
}
