//! Hand-run: switch the `spike` MCP server with Hanger's own switch code and
//! no app, so a `list_changed` spike can make Hanger's write with Hanger quit.
//!
//! Plan: docs/plans/2026-11-28-slice6-spike-applies-plan.md, Task 1b.
//!
//! Every test is `#[ignore]`. They act on the real `HOME`, so they never run in
//! the gates. Hanger's own backups and stash go under `$SPIKE_DIR/hanger`.
//! Nothing here prints a config value, only the receipt id.
//!
//! A throwaway-HOME run cannot use `cargo test`: under `HOME=<tmp>` rustup
//! cannot choose a toolchain. Build first, then run the built binary:
//! `cargo test --test spike_switch_live --no-run`, then
//! `HOME=<tmp> SPIKE_ENGINE=.. SPIKE_ENABLED=.. SPIKE_DIR=.. \
//!   target/debug/deps/spike_switch_live-<hash> switch_spike --ignored --nocapture`.
//!
//! ```text
//! SPIKE_ENGINE=codex SPIKE_ENABLED=false SPIKE_DIR=<dir> \
//!   cargo test --test spike_switch_live switch_spike -- --ignored --nocapture
//! SPIKE_RECEIPT=<id> SPIKE_ENGINE=codex SPIKE_DIR=<dir> \
//!   cargo test --test spike_switch_live undo_spike -- --ignored --nocapture
//! ```

use std::path::PathBuf;

use tauri_app_lib::engine_status::{clis, resolve};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchPlaces};

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn places() -> SwitchPlaces {
    let spike_dir = PathBuf::from(var("SPIKE_DIR"));
    assert!(spike_dir.is_absolute(), "SPIKE_DIR must be an absolute path");
    SwitchPlaces::under(PathBuf::from(var("HOME")), "/".into(), &spike_dir.join("hanger"))
}

/// The same lookup `lib.rs` makes: only Claude Code is switched through its CLI.
async fn cli(engine_id: &str) -> ClaudeCli {
    if !ops::uses_claude_cli(engine_id) {
        return ClaudeCli { program: None, path_env: String::new() };
    }
    let path_env = resolve::search_path().await;
    let program = clis::cli_for(engine_id).and_then(|c| resolve::resolve_in(c.bin, &path_env));
    ClaudeCli { program, path_env }
}

#[tokio::test]
#[ignore = "hand-run against the real HOME; see the module doc"]
async fn switch_spike() {
    let engine = var("SPIKE_ENGINE");
    let enabled = match var("SPIKE_ENABLED").as_str() {
        "true" => true,
        "false" => false,
        other => panic!("SPIKE_ENABLED must be true or false, got {other}"),
    };
    let places = places();
    let mut matches: Vec<_> = ops::context_for(&places, &engine, |_| None)
        .items
        .into_iter()
        .filter(|item| item.name == "spike")
        .collect();
    assert_eq!(matches.len(), 1, "expected exactly one server named spike in {engine}'s context, found {}", matches.len());
    let item = matches.remove(0);
    // Name and tier only: the key and config path can embed a path.
    println!("ITEM=name:{} tier:{}", item.name, item.tier);
    let key = item.key;
    let reply = ops::set_enabled_for(&places, &cli(&engine).await, &engine, &key, enabled, |_| None)
        .await
        .unwrap_or_else(|failure| panic!("the switch was refused: {failure:?}"));
    let receipt = reply.receipt_id.expect("the switch changed nothing, so there is no receipt to undo");
    println!("RECEIPT={receipt}");
}

#[tokio::test]
#[ignore = "hand-run against the real HOME; see the module doc"]
async fn undo_spike() {
    let engine = var("SPIKE_ENGINE");
    let receipt = var("SPIKE_RECEIPT");
    let places = places();
    ops::undo_for(&places, &cli(&engine).await, &engine, &receipt, |_| None)
        .await
        .unwrap_or_else(|failure| panic!("the undo was refused: {failure:?}"));
    println!("UNDONE={receipt}");
}
