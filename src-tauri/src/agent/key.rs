//! Where the Anthropic key comes from: the person's login shell, asked at
//! each spawn. It is never cached, stored, logged or sent over IPC; only
//! `KeySource` crosses IPC. Settings files are never read for a key.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::engine_status::run::run_capture;

const KEY_START: &str = "__HANGER_KEY_START__";
const KEY_END: &str = "__HANGER_KEY_END__";
const KEY_SCRIPT: &str = r#"printf '__HANGER_KEY_START__%s__HANGER_KEY_END__' "$ANTHROPIC_API_KEY""#;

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
