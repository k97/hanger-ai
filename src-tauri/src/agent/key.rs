//! Where a provider's key comes from: the Keychain first (what the person typed
//! into Hanger), then the login shell, asked at each use. A shell value is never
//! cached or stored; no key is ever logged or sent over IPC, and only
//! `KeySource` crosses it. Settings files are never read for a key.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::keystore::{KeyError, KeyStore, Provider, SecretKey};
use crate::engine_status::run::run_capture;

const KEY_START: &str = "__HANGER_KEY_START__";
const KEY_END: &str = "__HANGER_KEY_END__";

/// One shell statement per variable of `provider`, run when that variable is
/// non-empty and every earlier one was empty, so the first set one wins. Only
/// `[`, `printf`, `&&` and `;` appear, which sh, bash, zsh, fish and ksh all read.
/// `printf` is a builtin in each, so an expanded value is never an argument of a
/// process the shell starts: it cannot show in `ps`. A shell without a builtin
/// `printf` would break that.
fn first_set(provider: Provider, then: impl Fn(&str) -> String) -> String {
    let vars = provider.env_vars();
    vars.iter()
        .enumerate()
        .map(|(i, var)| {
            let earlier: String = vars[..i].iter().map(|e| format!("[ -z \"${e}\" ] && ")).collect();
            format!("{earlier}[ -n \"${var}\" ] && {}; ", then(var))
        })
        .collect()
}

/// Prints `provider`'s value between a marker pair, or nothing when none is set.
/// The trailing `true` keeps the shell's exit status 0 when nothing printed.
fn value_script(provider: Provider) -> String {
    format!("{}true", first_set(provider, |var| format!("printf '{KEY_START}%s{KEY_END}' \"${var}\"")))
}

fn present_marker(provider: Provider) -> String {
    format!("__HANGER_KEY_PRESENT__{}__", provider.id())
}

/// Prints one marker per provider that has a key, never a value.
fn presence_script() -> String {
    let all: String = Provider::ALL.map(|p| first_set(p, |_| format!("printf '{}'", present_marker(p)))).concat();
    format!("{all}true")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeySource {
    Keychain,
    Shell,
    None,
}

/// What `get_ai_key_status` sends for one provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AiKeyStatus {
    pub provider: Provider,
    pub state: KeySource,
}

/// `provider`'s key as `shell` sees it, started the way a terminal starts it
/// (`resolve::path_from_shell`'s method); for Gemini, the first non-empty of
/// `GEMINI_API_KEY` and `GOOGLE_API_KEY`. The script names no other provider's
/// variable. `None` when the shell times out, exits non-zero, prints no marker
/// pair, or the value is empty.
pub async fn key_from_shell(shell: &Path, provider: Provider, timeout: Duration) -> Option<String> {
    let script = value_script(provider);
    let captured = run_capture(shell, &["-l", "-i", "-c", &script], None, &[], timeout).await?;
    if !captured.ok {
        return None;
    }
    let after_start = captured.stdout.rfind(KEY_START)? + KEY_START.len();
    let rest = &captured.stdout[after_start..];
    let value = &rest[..rest.find(KEY_END)?];
    (!value.is_empty()).then(|| value.to_string())
}

/// Which providers have a non-empty key in `shell`, in `Provider::ALL` order,
/// from one shell and without any value being printed, so a status check holds
/// no key. All false when the shell times out, fails or prints no marker.
pub async fn key_states_in_shell(shell: &Path, timeout: Duration) -> Vec<(Provider, bool)> {
    let script = presence_script();
    let out = run_capture(shell, &["-l", "-i", "-c", &script], None, &[], timeout).await;
    let out = out.filter(|c| c.ok).map(|c| c.stdout).unwrap_or_default();
    Provider::ALL.iter().map(|&p| (p, out.contains(&present_marker(p)))).collect()
}

/// Whether `shell` has a non-empty `ANTHROPIC_API_KEY`. Kept until readiness
/// moves to `key_status`.
pub async fn key_source_in_shell(shell: &Path, timeout: Duration) -> KeySource {
    let states = key_states_in_shell(shell, timeout).await;
    if states.iter().any(|&(p, there)| p == Provider::Anthropic && there) { KeySource::Shell } else { KeySource::None }
}

/// The key to use for `provider`: the Keychain wins. A Keychain error counts as
/// "none there" and the shell is asked, so a locked Keychain never blocks a
/// person whose key is in their environment. `None` with neither.
pub async fn resolve_key(
    store: &dyn KeyStore,
    shell: &Path,
    provider: Provider,
    timeout: Duration,
) -> Option<(SecretKey, KeySource)> {
    if let Ok(Some(key)) = store.get(provider) {
        return Some((key, KeySource::Keychain));
    }
    key_from_shell(shell, provider, timeout).await.map(|v| (SecretKey::new(v), KeySource::Shell))
}

/// Where each provider's key comes from, in `Provider::ALL` order: the Keychain
/// per provider, then one shell for those it lacks (none if it lacks none).
pub async fn key_status(store: &dyn KeyStore, shell: &Path, timeout: Duration) -> Vec<(Provider, KeySource)> {
    let mut status: Vec<(Provider, KeySource)> = Provider::ALL
        .iter()
        .map(|&p| (p, if matches!(store.get(p), Ok(Some(_))) { KeySource::Keychain } else { KeySource::None }))
        .collect();
    if status.iter().any(|&(_, s)| s == KeySource::None) {
        let in_shell = key_states_in_shell(shell, timeout).await;
        for (p, source) in status.iter_mut().filter(|(_, s)| *s == KeySource::None) {
            if in_shell.iter().any(|&(q, there)| q == *p && there) {
                *source = KeySource::Shell;
            }
        }
    }
    status
}

/// The fixed code for a store failure; no platform text reaches the webview.
fn code(e: KeyError) -> String {
    match e {
        KeyError::Empty => "empty_key",
        KeyError::TooLong => "key_too_long",
        KeyError::Unavailable | KeyError::Refused => "keychain_unavailable",
    }
    .to_string()
}

/// What `set_ai_key` does, with the store passed in so tests use a `MemoryStore`.
/// `Err` is a fixed code: `unknown_provider`, `empty_key`, `key_too_long`,
/// `keychain_unavailable`.
pub fn save_key(store: &dyn KeyStore, provider: &str, key: &str) -> Result<(), String> {
    let provider = Provider::parse(provider).ok_or("unknown_provider")?;
    store.set(provider, key).map_err(code)
}

/// What `clear_ai_key` does. `Err` is `unknown_provider` or `keychain_unavailable`.
pub fn clear_key(store: &dyn KeyStore, provider: &str) -> Result<(), String> {
    let provider = Provider::parse(provider).ok_or("unknown_provider")?;
    store.delete(provider).map_err(code)
}

/// The key, held for one spawn. No `Debug`, `Serialize` or `Display`, so it
/// cannot reach a log or the webview by accident.
///
/// ```compile_fail
/// fn show(auth: tauri_app_lib::agent::key::SpawnAuth) -> String {
///     format!("{:?}", auth)
/// }
/// ```
pub struct SpawnAuth {
    key: String,
}

impl SpawnAuth {
    /// The one environment entry the child is given.
    pub fn env(&self) -> (&'static str, &str) {
        ("ANTHROPIC_API_KEY", &self.key)
    }
}

pub async fn spawn_auth(shell: &Path, timeout: Duration) -> (KeySource, Option<SpawnAuth>) {
    match key_from_shell(shell, Provider::Anthropic, timeout).await {
        Some(key) => (KeySource::Shell, Some(SpawnAuth { key })),
        None => (KeySource::None, None),
    }
}
