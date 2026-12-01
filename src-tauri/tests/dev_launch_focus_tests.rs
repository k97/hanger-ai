//! A dev build must start quietly: `tauri dev` relaunches the app after every
//! Rust change, and each relaunch used to take the front from whatever was
//! being typed in. The release app must keep activating on launch.
//!
//! Two things take the front at launch, and both have to be turned off.
//! tao's `app_state::launched` calls `activateIgnoringOtherApps(true)` unless
//! told otherwise (tauri's `Builder::activate_ignoring_other_apps`, default
//! true), and the window's `focus` option (default true) decides
//! `makeKeyAndOrderFront` against `orderFront` when the window is built.
//! `launch_focus` decides both from the build mode and the
//! `HANGER_DEV_FOCUS=1` override, and takes the mode as an argument so both
//! builds are reachable from one test binary (`cargo test` only builds debug).

use std::path::Path;
use tauri_app_lib::dev_icon::launch_focus;

const OVERRIDE: &str = "HANGER_DEV_FOCUS";

#[test]
fn a_dev_build_starts_quietly_unless_asked_and_a_release_build_always_focuses() {
    assert!(!launch_focus(true, false), "dev with no override must not take focus");
    assert!(launch_focus(true, true), "HANGER_DEV_FOCUS=1 restores today's behaviour for dev");
    assert!(launch_focus(false, false), "release focuses");
    assert!(launch_focus(false, true), "release focuses whatever the override says");
}

/// The window the config declares is the release window: it must not opt out
/// of focus itself, and the first-click and traffic-light settings the dev
/// override must not disturb stay as they were.
#[test]
fn the_config_leaves_focus_to_the_default_and_keeps_its_window_settings() {
    let conf = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&conf).unwrap();
    let w = &parsed["app"]["windows"][0];
    assert!(w.get("focus").map_or(true, |f| f == true), "the config must not turn focus off for release: {w}");
    assert_eq!(w["acceptFirstMouse"], true);
    assert_eq!(w["trafficLightPosition"]["x"], 14);
    assert_eq!(w["trafficLightPosition"]["y"], 20.25);
}

/// The lines of `src/` that name `OVERRIDE` outside comments, each with the
/// attributes and signature of the item that holds it.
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
            let fn_at = (0..=i).rev().find(|&j| lines[j].trim_start().starts_with("fn ") || lines[j].contains(" fn ")).expect("not inside a function");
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
