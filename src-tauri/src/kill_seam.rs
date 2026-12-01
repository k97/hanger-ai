//! The kill seam: how a test stops Hanger in the middle of a swap, for real (plan `docs/plans/2026-12-01-agent-skill-search-and-install.md`,
//! R7 and section 8). A test runs the swap in a child process with `HANGER_TEST_KILL_AT` set to a point's name; the child aborts
//! there, and the parent runs the start-up pass on what the child left on disk.
//!
//! A debug build only. A release build has an empty `kill`, so nothing a person or a program sets in the environment can stop Hanger
//! in the middle of a swap, and the variable is read in this one item (`skill_swap_seam_tests` pins both). This is not under
//! `skill_source`, whose files may name no way to start a program (`skill_install_seams_tests`): an abort starts nothing.

/// Aborts the process here when the environment says this is the point to stop at.
#[cfg(debug_assertions)]
pub(crate) fn kill(at: &str) {
    if std::env::var("HANGER_TEST_KILL_AT").is_ok_and(|v| v == at) {
        std::process::abort();
    }
}

#[cfg(not(debug_assertions))]
pub(crate) fn kill(_at: &str) {}
