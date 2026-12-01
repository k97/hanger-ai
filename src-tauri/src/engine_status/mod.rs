//! Finding and running an engine's own command-line program, and reading what
//! it reports.
//!
//! An engine's CLI is the program its vendor ships for a terminal: `claude`
//! for Claude Code, `codex` for Codex, `gemini` for Gemini CLI. One line per
//! submodule:
//!
//! - `resolve` answers "which file would the user's terminal run for this
//!   name?" (`resolve::search_path`, `resolve::resolve_in`).
//! - `run` runs that file once and hands back what it printed
//!   (`run::run_capture_inheriting`).
//! - `stream` runs a file and hands back each stdout line as it prints
//!   (`stream::run_streaming`), with cancel by SIGINT and a timeout.
//! - `clis` tables the five engine CLIs (`clis::ENGINE_CLIS`: binary, where
//!   the latest version is published, sign-in probe, own update command,
//!   settings files). Data only.
//! - `version` parses a version out of a CLI's `--version` stdout and
//!   compares two.
//! - `install` classifies how a CLI was installed and names its update command.
//! - `auth` parses sign-in from a status command's output. The caller
//!   (`status::gather`, through `auth::auth_text`) passes stdout when it holds
//!   text and stderr otherwise, because some CLIs print there.
//! - `settings` locates each CLI's settings file and checks that it opens,
//!   without reading it.
//! - `latest` asks npm once a day for each CLI's newest version and caches the
//!   answer.
//! - `status` gathers all of it into one reading per engine, which `lib.rs`'s
//!   `get_engine_status` returns; it also names the installed CLIs the daily
//!   check asks npm about.
//!
//! Callers outside the module: `mcp::switch::vendor` runs `claude` through
//! `run::run_capture_inheriting`, and `lib.rs` finds `claude` through `resolve` for the
//! commands that switch a Claude Code server.

pub mod auth;
pub mod clis;
pub mod install;
pub mod latest;
pub mod resolve;
pub mod run;
pub mod settings;
pub mod status;
pub mod stream;
pub mod version;
