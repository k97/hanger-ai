//! Finding and running an engine's own command-line program.
//!
//! An engine's CLI is the program its vendor ships for a terminal: `claude`
//! for Claude Code, `codex` for Codex, `gemini` for Gemini CLI. Two things
//! are here, and no more:
//!
//! - `resolve` answers "which file would the user's terminal run for this
//!   name?" (`resolve::search_path`, `resolve::resolve_in`).
//! - `run` runs that file once and hands back what it printed
//!   (`run::run_capture`).
//!
//! Three things call it today: `mcp::switch::vendor` runs `claude` through
//! `run::run_capture`, `lib.rs` finds `claude` through `resolve` for the
//! commands that switch a Claude Code server, and `status::gather` runs every
//! engine CLI's version and sign-in command. It is written for two plans to
//! share:
//! Task 5 of `docs/plans/2026-11-24-context-control.md`, whose Task 6 is meant
//! to switch a Claude Code server through `claude mcp`, and
//! `docs/plans/2026-11-28-t19-engine-status-plan.md`.
//!
//! Two more modules hold the data those callers read: `clis` tables the five
//! engine CLIs (`clis::ENGINE_CLIS`: binary, where the latest version is
//! published, sign-in probe, own update command, settings files), and
//! `version` parses a version out of a CLI's output and compares two.
//! `install` classifies how a CLI was installed and names its update command.
//! `auth` reads sign-in from a status command's stdout. `settings` locates each
//! CLI's settings file and checks that it opens, without reading it. `latest`
//! asks npm once a day for each CLI's newest version and caches the answer.
//! `status` gathers all of it into one reading per engine, which
//! `lib.rs`'s `get_engine_status` returns; it also names the installed CLIs
//! the daily check asks npm about.

pub mod auth;
pub mod clis;
pub mod install;
pub mod latest;
pub mod resolve;
pub mod run;
pub mod settings;
pub mod status;
pub mod version;
