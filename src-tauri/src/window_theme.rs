//! The window's native theme at launch, from the saved `theme` preference.
//!
//! The window is transparent over a native vibrancy material that follows the
//! NSWindow appearance, so a saved light choice on a dark Mac opened on dark
//! material until the page's own `setTheme` call landed (about 0.28 s,
//! 2026-12-01). `setup` applies the stored choice before the page loads.
//! `auto`, nothing saved or anything unrecognised returns `None`: the window
//! keeps following the system, which is what those already mean.
use tauri::Theme;

pub fn startup_theme(pref: Option<&str>) -> Option<Theme> {
    match pref {
        Some("light") => Some(Theme::Light),
        Some("dark") => Some(Theme::Dark),
        _ => None,
    }
}
