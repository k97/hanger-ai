use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tauri_app_lib::engine_status::latest::{
    cache_key, check_all, dist_tags_url, parse_dist_tags, read_cache, LatestCache, NPM_BASE, PREF_CHECKS,
};
use tauri_app_lib::preferences::PreferencesStore;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const HOUR_MS: i64 = 3_600_000;
const NOW: i64 = 1_800_000_000_000;
const BODY: &str = r#"{"stable":"2.1.326","latest":"2.1.332"}"#;

/// Answers every request with `status` and `body`; returns its base URL and a request counter.
async fn stub(status: u16, body: &'static str) -> (String, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let hits = Arc::new(AtomicUsize::new(0));
    let n = hits.clone();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            n.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let r = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            let _ = s.write_all(r.as_bytes()).await;
        }
    });
    (base, hits)
}

fn store() -> (tempfile::TempDir, PreferencesStore) {
    let t = tempfile::tempdir().unwrap();
    let s = PreferencesStore::new(&t.path().join("hanger.db")).unwrap();
    (t, s)
}

fn seed(s: &PreferencesStore, id: &str, age_ms: i64) -> LatestCache {
    let c = LatestCache { latest: Some("1.0.0".into()), stable: None, checked_at_ms: NOW - age_ms };
    s.set_preference(&cache_key(id), &serde_json::to_string(&c).unwrap()).unwrap();
    c
}

#[test]
fn dist_tags_url_keeps_the_scope() {
    assert_eq!(
        dist_tags_url(NPM_BASE, "@openai/codex"),
        "https://registry.npmjs.org/-/package/@openai/codex/dist-tags"
    );
}

#[test]
fn parse_dist_tags_keeps_latest_and_stable() {
    let c = parse_dist_tags(r#"{"stable":"2.1.326","latest":"2.1.332","next":"2.1.332"}"#, 5).unwrap();
    assert_eq!((c.latest.as_deref(), c.stable.as_deref(), c.checked_at_ms), (Some("2.1.332"), Some("2.1.326"), 5));
    let c = parse_dist_tags(
        r#"{"preview":"0.72.0-preview.0","nightly":"0.71.0-nightly.20261124.gaafdfdfb5","latest":"0.71.1"}"#,
        5,
    )
    .unwrap();
    assert_eq!((c.latest.as_deref(), c.stable), (Some("0.71.1"), None));
    assert_eq!(parse_dist_tags(r#"{"latest":"nightly"}"#, 5), None);
    assert_eq!(parse_dist_tags("<html>", 5), None);
}

#[tokio::test]
async fn a_fresh_cache_is_not_rechecked() {
    let (_t, s) = store();
    let (base, hits) = stub(200, BODY).await;
    seed(&s, "claude", HOUR_MS);
    check_all(&s, &base, &[("claude", "@anthropic-ai/claude-code")], NOW, false).await;
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_stale_cache_is_rechecked() {
    let (_t, s) = store();
    let (base, hits) = stub(200, BODY).await;
    seed(&s, "claude", 25 * HOUR_MS);
    check_all(&s, &base, &[("claude", "@anthropic-ai/claude-code")], NOW, false).await;
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let c = read_cache(&s, "claude").unwrap();
    assert_eq!((c.latest.as_deref(), c.stable.as_deref(), c.checked_at_ms), (Some("2.1.332"), Some("2.1.326"), NOW));
}

#[tokio::test]
async fn force_rechecks_a_fresh_cache() {
    let (_t, s) = store();
    let (base, hits) = stub(200, BODY).await;
    seed(&s, "claude", HOUR_MS);
    check_all(&s, &base, &[("claude", "@anthropic-ai/claude-code")], NOW, true).await;
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_failed_check_keeps_the_previous_cache() {
    for (status, body) in [(500, "{}"), (200, "<html>")] {
        let (_t, s) = store();
        let (base, hits) = stub(status, body).await;
        let before = seed(&s, "claude", 25 * HOUR_MS);
        check_all(&s, &base, &[("claude", "@anthropic-ai/claude-code")], NOW, false).await;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(read_cache(&s, "claude"), Some(before));
    }
}

#[tokio::test]
async fn checks_off_means_no_request() {
    let (_t, s) = store();
    let (base, hits) = stub(200, BODY).await;
    s.set_preference(PREF_CHECKS, "off").unwrap();
    check_all(&s, &base, &[("claude", "@anthropic-ai/claude-code")], NOW, true).await;
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    assert_eq!(read_cache(&s, "claude"), None);
}

#[tokio::test]
async fn only_the_targets_given_are_asked() {
    let (_t, s) = store();
    let (base, hits) = stub(200, BODY).await;
    check_all(&s, &base, &[("codex", "@openai/codex")], NOW, false).await;
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert!(read_cache(&s, "codex").is_some());
    for id in ["claude", "gemini", "opencode", "antigravity"] {
        assert_eq!(read_cache(&s, id), None, "{id}");
    }
}

#[tokio::test]
async fn a_future_dated_cache_is_rechecked() {
    let (_t, s) = store();
    let (base, hits) = stub(200, BODY).await;
    seed(&s, "claude", -HOUR_MS);
    check_all(&s, &base, &[("claude", "@anthropic-ai/claude-code")], NOW, false).await;
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}
