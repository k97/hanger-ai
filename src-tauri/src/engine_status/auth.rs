//! Sign-in state, read only from what an engine's own status command prints.
//!
//! The raw output (stdout, or stderr when stdout is blank) is parsed and
//! dropped: it is never stored, logged or put in an error, because it can
//! carry an email, an org name or part of a key.
//! Only a coarse state and a short method token survive.

use super::clis::AuthProbe;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AuthState {
    SignedIn { method: Option<String> },
    SignedOut,
    NotReported,
}

#[derive(serde::Deserialize)]
struct ClaudeStatus {
    #[serde(rename = "loggedIn")]
    logged_in: Option<bool>,
    #[serde(rename = "authMethod")]
    auth_method: Option<String>,
}

/// The text `parse_auth` reads: stdout when it holds any non-whitespace text,
/// otherwise stderr. Not both joined: Claude's JSON must stay parseable when
/// the CLI also warns on stderr, and Codex prints its status to stderr alone.
pub fn auth_text<'a>(stdout: &'a str, stderr: &'a str) -> &'a str {
    if stdout.trim().is_empty() { stderr } else { stdout }
}

/// `output` is the status command's output (see `auth_text`), `None` when the
/// command produced no result. Callers pass the output of a command that
/// exited non-zero too: a signed-out CLI may say so and fail.
pub fn parse_auth(probe: AuthProbe, output: Option<&str>) -> AuthState {
    let Some(out) = output else { return AuthState::NotReported };
    match probe {
        AuthProbe::ClaudeJson => match serde_json::from_str::<ClaudeStatus>(out) {
            Ok(ClaudeStatus { logged_in: Some(true), auth_method }) => AuthState::SignedIn {
                method: auth_method.filter(|m| m != "none" && is_method_token(m)),
            },
            Ok(ClaudeStatus { logged_in: Some(false), .. }) => AuthState::SignedOut,
            _ => AuthState::NotReported,
        },
        AuthProbe::CodexText => {
            let line = out.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
            if line.starts_with("Logged in using") {
                let method = if line.contains("ChatGPT") {
                    Some("chatgpt")
                } else if line.contains("API key") {
                    Some("api_key")
                } else {
                    None
                };
                AuthState::SignedIn { method: method.map(String::from) }
            } else if line.starts_with("Not logged in") {
                AuthState::SignedOut
            } else {
                AuthState::NotReported
            }
        }
        // Never SignedOut: OpenCode runs on environment keys and free models.
        AuthProbe::OpenCodeJson => match serde_json::from_str::<Vec<serde_json::Value>>(out) {
            Ok(v) if !v.is_empty() => AuthState::SignedIn { method: None },
            _ => AuthState::NotReported,
        },
    }
}

/// `^[a-z0-9_.-]{1,32}$`, by hand: no regex crate here.
fn is_method_token(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-'))
}
