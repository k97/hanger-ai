//! The newest version each engine CLI has published, asked of npm once a day,
//! for the CLIs installed here, and kept in preferences. One GET per CLI, no headers beyond reqwest's own,
//! nothing about this machine in it. `engine_update_checks = "off"` stops all
//! of it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::version::parse_version;
use crate::preferences::PreferencesStore;

pub const NPM_BASE: &str = "https://registry.npmjs.org";
pub const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
pub const LOOP_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// "off" disables the check; absent or anything else is on.
pub const PREF_CHECKS: &str = "engine_update_checks";

static IN_FLIGHT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LatestCache {
    pub latest: Option<String>,
    pub stable: Option<String>,
    pub checked_at_ms: i64,
}

pub fn cache_key(engine_id: &str) -> String {
    format!("engine_latest:{engine_id}")
}

/// The `/` in a scoped package name stays as it is: npm answers it unescaped.
pub fn dist_tags_url(base: &str, package: &str) -> String {
    format!("{base}/-/package/{package}/dist-tags")
}

/// Only the `latest` and `stable` tags matter; each is kept only if it reads as a version.
pub fn parse_dist_tags(body: &str, checked_at_ms: i64) -> Option<LatestCache> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let tag = |k: &str| v.get(k)?.as_str().and_then(parse_version);
    let (latest, stable) = (tag("latest"), tag("stable"));
    (latest.is_some() || stable.is_some()).then_some(LatestCache { latest, stable, checked_at_ms })
}

pub fn checks_on(store: &PreferencesStore) -> bool {
    store.get_preference(PREF_CHECKS).ok().flatten().as_deref() != Some("off")
}

pub fn read_cache(store: &PreferencesStore, engine_id: &str) -> Option<LatestCache> {
    let raw = store.get_preference(&cache_key(engine_id)).ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

async fn fetch(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let resp = client.get(url).send().await.map_err(|e| e.without_url().to_string())?;
    if !resp.status().is_success() {
        return Err(format!("status {}", resp.status()));
    }
    resp.text().await.map_err(|e| e.without_url().to_string())
}

/// `base` is a parameter so tests can point at a local stub. A failed check
/// leaves the previous cache as it was.
pub async fn check_all(store: &PreferencesStore, base: &str, targets: &[(&str, &str)], now_ms: i64, force: bool) {
    if !checks_on(store) {
        return;
    }
    let Ok(client) = reqwest::Client::builder().timeout(REQUEST_TIMEOUT).build() else {
        return;
    };
    for (id, package) in targets {
        let fresh = read_cache(store, id).is_some_and(|c| (0..MAX_AGE.as_millis() as i64).contains(&(now_ms - c.checked_at_ms)));
        if fresh && !force {
            continue;
        }
        let parsed = match fetch(&client, &dist_tags_url(base, package)).await {
            Ok(body) => parse_dist_tags(&body, now_ms).ok_or_else(|| "no usable tag".to_string()),
            Err(e) => Err(e),
        };
        match parsed {
            Ok(c) => {
                if let Err(e) = store.set_preference(&cache_key(id), &serde_json::to_string(&c).unwrap_or_default()) {
                    log::warn!("engine latest-version cache write failed for {id}: {e}");
                }
            }
            Err(e) => log::warn!("engine latest-version check failed for {id}: {e}"),
        }
    }
}

/// Once at launch, then every `LOOP_EVERY`. The in-flight flag lives here, not
/// in `check_all`, so parallel tests share no global.
pub fn spawn_daily(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(LOOP_EVERY);
        loop {
            interval.tick().await;
            if IN_FLIGHT.swap(true, Ordering::SeqCst) {
                continue;
            }
            if let Ok(store) = crate::get_store(&app) {
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as i64);
                let targets = super::status::check_targets(&super::resolve::search_path().await);
                check_all(&store, NPM_BASE, &targets, now_ms, false).await;
            }
            IN_FLIGHT.store(false, Ordering::SeqCst);
        }
    });
}
