//! The key store against `MemoryStore` only. Every value is a made-up string.
//! The Keychain-backed store is never built here: the guard at the bottom fails
//! any source file outside `agent/keystore.rs` and `lib.rs` that names it.

use std::path::{Path, PathBuf};

use tauri_app_lib::agent::keystore::{KeyError, KeyStore, MemoryStore, Provider};

fn store() -> MemoryStore {
    MemoryStore::default()
}

fn saved(s: &MemoryStore, p: Provider) -> Option<String> {
    s.get(p).unwrap().map(|k| k.expose().to_string())
}

#[test]
fn set_get_delete_round_trip() {
    let s = store();
    assert_eq!(saved(&s, Provider::Anthropic), None);
    s.set(Provider::Anthropic, "sk-ant-test-0000").unwrap();
    assert_eq!(saved(&s, Provider::Anthropic).as_deref(), Some("sk-ant-test-0000"));
    s.delete(Provider::Anthropic).unwrap();
    assert_eq!(saved(&s, Provider::Anthropic), None);
}

#[test]
fn providers_do_not_share_a_slot() {
    let s = store();
    s.set(Provider::OpenAi, "sk-test-1111").unwrap();
    assert_eq!(saved(&s, Provider::OpenAi).as_deref(), Some("sk-test-1111"));
    assert_eq!(saved(&s, Provider::Anthropic), None);
    assert_eq!(saved(&s, Provider::Gemini), None);
}

#[test]
fn set_replaces_the_old_value() {
    let s = store();
    s.set(Provider::Gemini, "first-test").unwrap();
    s.set(Provider::Gemini, "second-test").unwrap();
    assert_eq!(saved(&s, Provider::Gemini).as_deref(), Some("second-test"));
}

#[test]
fn empty_and_whitespace_only_values_are_refused_and_store_nothing() {
    let s = store();
    for v in ["", " ", "\n", " \t\r\n "] {
        assert_eq!(s.set(Provider::Anthropic, v), Err(KeyError::Empty), "{v:?}");
    }
    assert_eq!(saved(&s, Provider::Anthropic), None);
}

#[test]
fn the_length_limit_is_512_bytes() {
    let s = store();
    s.set(Provider::OpenAi, &"a".repeat(512)).unwrap();
    assert_eq!(s.set(Provider::OpenAi, &"a".repeat(513)), Err(KeyError::TooLong));
    // Bytes, not characters: 257 two-byte characters are 514 bytes.
    assert_eq!(s.set(Provider::OpenAi, &"é".repeat(257)), Err(KeyError::TooLong));
    // A refused value leaves the saved one alone.
    assert_eq!(saved(&s, Provider::OpenAi).as_deref(), Some("a".repeat(512).as_str()));
}

#[test]
fn one_trailing_newline_is_trimmed_and_no_more() {
    let s = store();
    s.set(Provider::Anthropic, "sk-test-2222\n").unwrap();
    assert_eq!(saved(&s, Provider::Anthropic).as_deref(), Some("sk-test-2222"));
    s.set(Provider::Anthropic, "sk-test-3333\r\n").unwrap();
    assert_eq!(saved(&s, Provider::Anthropic).as_deref(), Some("sk-test-3333"));
    s.set(Provider::Anthropic, "sk-test-4444\n\n").unwrap();
    assert_eq!(saved(&s, Provider::Anthropic).as_deref(), Some("sk-test-4444\n"));
}

#[test]
fn the_limit_applies_after_the_newline_is_trimmed() {
    let s = store();
    s.set(Provider::Gemini, &format!("{}\n", "a".repeat(512))).unwrap();
    assert_eq!(saved(&s, Provider::Gemini).map(|k| k.len()), Some(512));
}

#[test]
fn deleting_an_absent_key_is_ok() {
    let s = store();
    assert_eq!(s.delete(Provider::Gemini), Ok(()));
    s.set(Provider::Gemini, "gem-test").unwrap();
    s.delete(Provider::Gemini).unwrap();
    assert_eq!(s.delete(Provider::Gemini), Ok(()));
}

#[test]
fn provider_ids_parse_and_round_trip_in_order() {
    let ids: Vec<&str> = Provider::ALL.iter().map(|p| p.id()).collect();
    assert_eq!(ids, ["anthropic", "openai", "gemini"]);
    for p in Provider::ALL {
        assert_eq!(Provider::parse(p.id()), Some(p));
        assert_eq!(serde_json::to_string(&p).unwrap(), format!("\"{}\"", p.id()));
        assert_eq!(serde_json::from_str::<Provider>(&format!("\"{}\"", p.id())).unwrap(), p);
    }
}

#[test]
fn parse_rejects_unknown_and_path_like_ids() {
    for bad in ["", "Anthropic", "claude", "anthropic ", "../anthropic", "anthropic/../openai", "a/b", "openai\0", "./gemini"] {
        assert_eq!(Provider::parse(bad), None, "{bad:?}");
    }
    assert!(serde_json::from_str::<Provider>("\"../anthropic\"").is_err());
}

#[test]
fn shell_variable_names_per_provider() {
    assert_eq!(Provider::Anthropic.env_vars(), ["ANTHROPIC_API_KEY"]);
    assert_eq!(Provider::OpenAi.env_vars(), ["OPENAI_API_KEY"]);
    // Gemini reads GEMINI_API_KEY first and falls back to GOOGLE_API_KEY.
    assert_eq!(Provider::Gemini.env_vars(), ["GEMINI_API_KEY", "GOOGLE_API_KEY"]);
}

// ---- the source guard --------------------------------------------------

/// The Keychain-backed store's name, assembled so this file does not contain it.
const KEYCHAIN_TYPE: &str = concat!("Keychain", "Store");

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Files under `src-tauri/` that name the Keychain-backed store, as paths relative to it.
fn files_naming_the_keychain_store() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("tests"), &mut files);
    let mut named: Vec<String> = files
        .iter()
        .filter(|f| std::fs::read_to_string(f).is_ok_and(|s| s.contains(KEYCHAIN_TYPE)))
        .map(|f| f.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    named.sort();
    named
}

#[test]
fn no_test_can_construct_the_keychain_store() {
    let named = files_naming_the_keychain_store();
    let allowed = ["src/agent/keystore.rs", "src/lib.rs"];
    let stray: Vec<&String> = named.iter().filter(|f| !allowed.contains(&f.as_str())).collect();
    assert!(stray.is_empty(), "the Keychain-backed store is named outside {allowed:?}: {stray:?}");
    // The guard has to see the definition, or an empty scan would pass it.
    assert!(named.iter().any(|f| f == "src/agent/keystore.rs"), "scan found {named:?}");
}
