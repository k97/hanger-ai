//! Where the Anthropic key comes from: the person's login shell, asked at
//! each spawn. It is never cached, stored, logged or sent over IPC; only
//! `KeySource` crosses IPC. Settings files are never read for a key.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::engine_status::run::run_capture;

const KEY_START: &str = "__HANGER_KEY_START__";
const KEY_END: &str = "__HANGER_KEY_END__";
/// `printf` is a builtin in every login shell (sh, bash, zsh, fish, ksh), so the
/// expanded value is never an argument of a process the shell starts: it
/// cannot show in `ps`. A shell without a builtin `printf` would break that.
const KEY_SCRIPT: &str = r#"printf '__HANGER_KEY_START__%s__HANGER_KEY_END__' "$ANTHROPIC_API_KEY""#;
/// Readiness only asks whether a key is set: this prints a marker, never the value.
const PRESENT: &str = "__HANGER_KEY_PRESENT__";
const PRESENCE_SCRIPT: &str = r#"[ -n "$ANTHROPIC_API_KEY" ] && printf '__HANGER_KEY_PRESENT__'"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeySource {
    Shell,
    None,
}

/// `ANTHROPIC_API_KEY` as `shell` sees it, started the way a terminal starts
/// it (`resolve::path_from_shell`'s method). `None` when the shell times out,
/// exits non-zero, prints no marker pair, or the value is empty.
pub async fn key_from_shell(shell: &Path, timeout: Duration) -> Option<String> {
    let captured = run_capture(shell, &["-l", "-i", "-c", KEY_SCRIPT], None, &[], timeout).await?;
    if !captured.ok {
        return None;
    }
    let after_start = captured.stdout.rfind(KEY_START)? + KEY_START.len();
    let rest = &captured.stdout[after_start..];
    let value = &rest[..rest.find(KEY_END)?];
    (!value.is_empty()).then(|| value.to_string())
}

/// Whether `shell` has a non-empty `ANTHROPIC_API_KEY`, asked the way
/// `key_from_shell` asks, without the value ever being printed, so a readiness
/// check holds no key. `None` when the shell times out, fails or prints no marker.
pub async fn key_source_in_shell(shell: &Path, timeout: Duration) -> KeySource {
    let present = run_capture(shell, &["-l", "-i", "-c", PRESENCE_SCRIPT], None, &[], timeout).await;
    if present.is_some_and(|c| c.ok && c.stdout.contains(PRESENT)) { KeySource::Shell } else { KeySource::None }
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
    match key_from_shell(shell, timeout).await {
        Some(key) => (KeySource::Shell, Some(SpawnAuth { key })),
        None => (KeySource::None, None),
    }
}
