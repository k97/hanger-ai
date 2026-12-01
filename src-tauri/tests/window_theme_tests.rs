//! A saved light choice on a dark Mac must not open dark.
//!
//! The window is transparent over a native `sidebar` vibrancy material
//! (`tauri.conf.json`), and that material follows the NSWindow's appearance,
//! which is the system's until someone sets it. The page's `bootTheme()`
//! (`src/utils/themeBoot.ts`) sets it from a webview-side cache, but only after
//! the page has loaded and an IPC call has gone out, so the screenshot pass of
//! 2026-12-01 (`m01-first-paint-light-pref-sysdark`) still saw about 0.28 s of
//! dark material at every launch. No script in `index.html` can reach it: the
//! material is painted by AppKit under a transparent webview. The one thing that
//! can is the Rust side asking the window for the saved theme in `setup`, before
//! the page loads; the store is readable there (the consent flags are read from
//! it in the same closure).
//!
//! `startup_theme` is the decision, pure so `cargo test` can pin it. That the
//! material really starts light needs a launch on a dark Mac and a frame.

use tauri::Theme;
use tauri_app_lib::window_theme::startup_theme;

#[test]
fn a_saved_light_or_dark_choice_is_the_windows_native_theme() {
    assert_eq!(startup_theme(Some("light")), Some(Theme::Light));
    assert_eq!(startup_theme(Some("dark")), Some(Theme::Dark));
}

#[test]
fn auto_nothing_saved_or_anything_unrecognised_leaves_the_window_on_the_system() {
    for pref in [Some("auto"), None, Some(""), Some("Light"), Some("sepia")] {
        assert_eq!(startup_theme(pref), None, "{pref:?}");
    }
}

#[test]
fn setup_asks_the_window_for_it_before_the_page_loads() {
    let lib = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    let setup = &lib[lib.find(".setup(|app| {").expect("setup closure")..];
    let call = setup.find("window_theme::startup_theme(").expect("setup reads the saved theme through startup_theme");
    let set = setup.find(".set_theme(Some(").expect("setup applies it to the window");
    assert!(call < set, "the theme is decided before it is applied");
    assert!(
        setup.find("get_preference(\"theme\")").is_some_and(|i| i < set),
        "the choice comes from the stored `theme` preference, the key App.tsx reads"
    );
}
