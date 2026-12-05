pub mod agent;
pub mod agents;
pub mod annotations;
pub mod dev_icon;
pub mod diagnostics;
pub mod domain;
pub mod editors;
pub mod engine_kinds;
pub mod engine_status;
pub mod linkmap;
pub mod mcp;
pub mod mcp_server;
pub mod menu;
pub mod provenance;
pub mod recent;
pub mod scanner;
pub mod search;
pub mod store_read;
pub mod skill_budget;
pub mod skill_source;
mod kill_seam;
pub mod skill_switch;
pub mod telemetry;
pub mod updates;
pub mod usage;
pub mod vendor_cli;
mod transactional;
pub mod preferences;
pub mod profiles;
pub mod watcher;
pub mod scan;
pub mod window_drag;
pub mod window_theme;

use domain::Inventory;
use scanner::DirectoryScanner;
use transactional::write_transactional;
use preferences::{PreferencesStore, SanitisedError};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager};

pub static CRASH_CONSENT_ENABLED: AtomicBool = AtomicBool::new(false);
pub static USAGE_CONSENT_ENABLED: AtomicBool = AtomicBool::new(false);
static SENTRY_GUARD: Mutex<Option<sentry::ClientInitGuard>> = Mutex::new(None);

fn lock_sentry_guard() -> std::sync::MutexGuard<'static, Option<sentry::ClientInitGuard>> {
    SENTRY_GUARD.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
pub struct ScanManager {
    pub active_scans: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl ScanManager {
    pub fn lock_active_scans(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<AtomicBool>>> {
        self.active_scans.lock().unwrap_or_else(|e| e.into_inner())
    }
}

static SCAN_COUNTER: AtomicU64 = AtomicU64::new(1);

fn next_scan_id() -> String {
    let id = SCAN_COUNTER.fetch_add(1, Ordering::SeqCst);
    format!("scan-{}", id)
}

fn sanitise_stacktrace(stacktrace: &mut sentry::protocol::Stacktrace) {
    for frame in stacktrace.frames.iter_mut() {
        if let Some(ref mut abs_path) = frame.abs_path {
            *abs_path = preferences::sanitise_msg(abs_path);
        }
        if let Some(ref mut package) = frame.package {
            *package = preferences::sanitise_msg(package);
        }
    }
}

pub fn before_send_sanitised(mut event: sentry::protocol::Event<'static>) -> Option<sentry::protocol::Event<'static>> {
    if !CRASH_CONSENT_ENABLED.load(Ordering::SeqCst) {
        return None;
    }

    // A panic on the counting thread can quote the session line it was reading, which no sanitiser can recognise.
    // This hook runs on the thread that panicked: the type and the stack go, what it said does not.
    if std::thread::current().name() == Some(usage::worker::THREAD_NAME) {
        event.message = None;
        for exception in event.exception.values.iter_mut() {
            exception.value = None;
        }
    }

    if let Some(ref mut msg) = event.message {
        *msg = preferences::sanitise_msg(msg);
    }

    for exception in event.exception.values.iter_mut() {
        if let Some(ref mut val) = exception.value {
            let clean = preferences::sanitise_msg(val);
            *val = clean;
        }
        if let Some(ref mut stacktrace) = exception.stacktrace {
            sanitise_stacktrace(stacktrace);
        }
        if let Some(ref mut raw_stacktrace) = exception.raw_stacktrace {
            sanitise_stacktrace(raw_stacktrace);
        }
    }

    for thread in event.threads.values.iter_mut() {
        if let Some(ref mut stacktrace) = thread.stacktrace {
            sanitise_stacktrace(stacktrace);
        }
        if let Some(ref mut raw_stacktrace) = thread.raw_stacktrace {
            sanitise_stacktrace(raw_stacktrace);
        }
    }

    for breadcrumb in event.breadcrumbs.values.iter_mut() {
        if let Some(ref mut msg) = breadcrumb.message {
            let clean = preferences::sanitise_msg(msg);
            *msg = clean;
        }
    }

    for value in event.extra.values_mut() {
        if let serde_json::Value::String(ref mut s) = value {
            let clean = preferences::sanitise_msg(s);
            *s = clean;
        }
    }

    for value in event.tags.values_mut() {
        let clean = preferences::sanitise_msg(value);
        *value = clean;
    }

    let debug_meta = event.debug_meta.to_mut();
    for image in debug_meta.images.iter_mut() {
        match image {
            sentry::protocol::DebugImage::Apple(ref mut img) => {
                img.name = preferences::sanitise_msg(&img.name);
            }
            sentry::protocol::DebugImage::Symbolic(ref mut img) => {
                img.name = preferences::sanitise_msg(&img.name);
                if let Some(ref mut debug_file) = img.debug_file {
                    *debug_file = preferences::sanitise_msg(debug_file);
                }
            }
            sentry::protocol::DebugImage::Wasm(ref mut img) => {
                img.name = preferences::sanitise_msg(&img.name);
                img.code_file = preferences::sanitise_msg(&img.code_file);
                if let Some(ref mut debug_file) = img.debug_file {
                    *debug_file = preferences::sanitise_msg(debug_file);
                }
            }
            _ => {}
        }
    }

    Some(event)
}

fn init_sentry_client(enabled: bool) {
    let mut guard_lock = lock_sentry_guard();
    *guard_lock = None;

    if enabled {
        if let Some(dsn) = option_env!("SENTRY_DSN") {
            if !dsn.is_empty() {
                println!("[Telemetry] Sentry compiling: DSN present, length = {}", dsn.len());
                let options = sentry::ClientOptions {
                    dsn: dsn.parse().ok(),
                    debug: true,
                    before_send: Some(Arc::new(Box::new(before_send_sanitised))),
                    ..Default::default()
                };
                let guard = sentry::init(options);
                *guard_lock = Some(guard);
            } else {
                println!("[Telemetry] Sentry compiling: DSN is empty string");
            }
        } else {
            println!("[Telemetry] Sentry compiling: DSN is None");
        }
    } else {
        sentry::Hub::current().bind_client(None);
    }
}

/// How an unset `consent_usage` preference reads at startup.
///
/// The row does not exist until the user passes the onboarding consent step,
/// so `None` has to mean something. It meant off, through
/// `unwrap_or_default() == "true"` flattening `None` to `""`. It now means on:
/// Hanger is a local utility and usage events are what tell its development
/// where to go (Karthik's ruling, 2026-08-26). The onboarding screen carries
/// the box pre-ticked, so the choice is still shown before anything is sent.
///
/// An explicitly stored value always wins. A user who turned analytics off
/// stays off across restarts, and an empty string is a written value rather
/// than an absent one.
pub fn usage_consent_from_stored(stored: Option<String>) -> bool {
    match stored {
        Some(value) => value == "true",
        None => true,
    }
}

fn get_telemetry_client_id(store: &PreferencesStore) -> Option<String> {
    if let Ok(Some(client_id)) = store.get_preference("telemetry_client_id") {
        if !client_id.is_empty() {
            return Some(client_id);
        }
    }
    if USAGE_CONSENT_ENABLED.load(Ordering::SeqCst) {
        let new_id = uuid::Uuid::new_v4().to_string();
        let _ = store.set_preference("telemetry_client_id", &new_id);
        Some(new_id)
    } else {
        None
    }
}

/// The GA4 property Hanger's desktop builds report into.
///
/// A measurement ID is a public identifier, not a credential: it appears in
/// the page source of every site running GA, and `SECURITY.md` already draws
/// this same line for the Sentry DSN. Baking it in removes a build-time secret
/// that had to be kept in sync with the API secret, and getting that pairing
/// wrong is silent — the two must belong to the same data stream or GA4
/// answers 401.
///
/// `GA4_MEASUREMENT_ID` still overrides it at build time, for reporting a
/// build into a different property.
pub const DEFAULT_MEASUREMENT_ID: &str = "G-FSF08F45QS";

/// The measurement ID this build reports into.
pub fn measurement_id() -> &'static str {
    option_env!("GA4_MEASUREMENT_ID").unwrap_or(DEFAULT_MEASUREMENT_ID)
}

/// The log line for a GA4 response that was delivered but not accepted, or
/// `None` when it was.
///
/// GA4 answers an accepted event with 204, and a bad `measurement_id` /
/// `api_secret` pair with 401. The dispatch used to match only on transport
/// errors, so a 401 and a delivered event produced identical output — nothing
/// — and "are analytics working?" could not be answered from the running app.
///
/// The status is all this carries. The request URL holds the API secret in its
/// query string and is never part of a log line.
pub fn dispatch_status_line(status: u16) -> Option<String> {
    if (200..300).contains(&status) {
        None
    } else {
        Some(format!(
            "[Telemetry] GA4 did not accept the event: HTTP {}",
            status
        ))
    }
}

/// The log line for a GA4 request that never completed, with the URL stripped.
///
/// `reqwest::Error`'s `Debug` embeds the URL the request was built from, and
/// that URL carries `api_secret`. Printing the error whole wrote the
/// credential into the app log. `without_url` is reqwest's own affordance for
/// exactly this; `leak_tests.rs` asserts the raw error really does carry the
/// secret before asserting this line does not, so the control cannot pass by
/// accident.
pub fn dispatch_error_line(e: reqwest::Error) -> String {
    format!("[Telemetry] GA4 dispatch failed: {:?}", e.without_url())
}

/// The line for a validation-endpoint answer, naming the event it was for.
/// Without the name, a run that printed three lines could not say which three
/// events they were; attributing them on 2026-08-29 meant counting lines
/// around a Rescan click.
pub fn debug_validation_line(name: &str, status: u16, text: &str) -> String {
    format!("[Telemetry Debug Validation] {name}: HTTP {status} — {text}")
}

pub async fn track_event_async(app: AppHandle, name: &str, params: serde_json::Value) {
    if !USAGE_CONSENT_ENABLED.load(Ordering::SeqCst) {
        return;
    }

    let measurement_id = measurement_id();
    // No default, deliberately: the ID is public but the secret is not, and an
    // absent secret is what stops an unconfigured developer build from
    // reporting into the production property.
    let api_secret = option_env!("GA4_API_SECRET").unwrap_or("");

    if measurement_id.is_empty() || api_secret.is_empty() {
        return;
    }

    let store = match get_store(&app) {
        Ok(s) => s,
        Err(_) => return,
    };

    let client_id = match get_telemetry_client_id(&store) {
        Some(cid) => cid,
        None => return,
    };

    let is_debug = option_env!("GA4_DEBUG_ENDPOINT").is_some() || cfg!(test);
    let url = if is_debug {
        format!(
            "https://www.google-analytics.com/debug/mp/collect?measurement_id={}&api_secret={}",
            measurement_id, api_secret
        )
    } else {
        format!(
            "https://www.google-analytics.com/mp/collect?measurement_id={}&api_secret={}",
            measurement_id, api_secret
        )
    };

    // The session is touched only for an event that will actually be sent —
    // after the consent, secret and client-id gates above — so a refused
    // install never advances a session it does not report.
    let body = telemetry::build_payload(&client_id, name, params, telemetry::session_params_now());

    let client = reqwest::Client::new();
    match client.post(&url).json(&body).send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            if is_debug {
                // The debug endpoint validates the payload and describes what
                // it disliked, which the status alone does not.
                if let Ok(text) = resp.text().await {
                    println!("{}", debug_validation_line(name, status, &text));
                }
            } else if let Some(line) = dispatch_status_line(status) {
                eprintln!("{}", line);
            }
        }
        Err(e) => {
            eprintln!("{}", dispatch_error_line(e));
        }
    }
}

pub fn track_event(app: AppHandle, name: &str, params: serde_json::Value) {
    let name_str = name.to_string();
    tauri::async_runtime::spawn(async move {
        track_event_async(app, &name_str, params).await;
    });
}

/// An engine key the webview could not map to a brand mark, shaped for the
/// `engine_icon_unmapped` event. Keys are product identifiers the backend
/// itself minted (`cursor`, `kiro`), never paths or user text; anything
/// outside that shape is dropped here, before it can reach `track_event`.
pub fn sanitise_engine_key(raw: &str) -> Option<String> {
    let key = raw.trim().to_ascii_lowercase();
    if key.is_empty() || key.chars().count() > 48 {
        return None;
    }
    if !key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return None;
    }
    Some(key)
}

/// `{ engine_key, engine_name? }` — the name is a backend display_name or the
/// raw identifier the UI held, trimmed and capped at 64 chars; a path is never
/// a name and is dropped.
pub fn unmapped_engine_payload(engine_key: &str, engine_name: Option<&str>) -> serde_json::Value {
    let name: Option<String> = engine_name
        .map(str::trim)
        .filter(|n| !n.is_empty() && !n.contains('/') && !n.contains('\\'))
        .map(|n| n.chars().take(64).collect());
    match name {
        Some(n) => serde_json::json!({ "engine_key": engine_key, "engine_name": n }),
        None => serde_json::json!({ "engine_key": engine_key }),
    }
}

/// The webview drew the generic mark for an engine it could not map. Consent,
/// client id and the debug endpoint are all `track_event`'s concern.
#[tauri::command]
fn report_unmapped_engine(app: AppHandle, engine_key: String, engine_name: Option<String>) {
    let Some(key) = sanitise_engine_key(&engine_key) else {
        return;
    };
    track_event(
        app,
        "engine_icon_unmapped",
        unmapped_engine_payload(&key, engine_name.as_deref()),
    );
}

/// The webview reports the screen it is showing, once per change
/// (`src/App.tsx`, the effect on `selectedSidebarItem`). Only one of the
/// names in `telemetry::SCREENS` becomes a `page_view` — a repository screen
/// arrives as `repo`, and anything else is dropped here, so a path can never
/// leave the machine as a title. Consent, client id and the debug endpoint
/// are all `track_event`'s concern.
#[tauri::command]
fn track_screen_view(app: AppHandle, screen: String) {
    let Some((title, location)) = telemetry::screen_page(&screen) else {
        return;
    };
    track_event(
        app,
        "page_view",
        serde_json::json!({ "page_title": title, "page_location": location }),
    );
}

pub(crate) fn get_db_path(app: &AppHandle) -> std::path::PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .join("hanger.db")
}

pub(crate) fn get_store(app: &AppHandle) -> Result<PreferencesStore, String> {
    let db_path = get_db_path(app);
    PreferencesStore::new(&db_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn link_directory(app: AppHandle, path: String) -> Result<String, String> {
    scanner::guard_engine_root(&path)?;
    let store = get_store(&app)?;
    store.link_directory(&path).map_err(|e| e.to_string())?;
    // The stored path is canonical, which may differ from what the directory
    // picker handed over. Return it so the caller can select the row that
    // actually exists rather than the path the user clicked.
    Ok(crate::preferences::PreferencesStore::canonical_root_path(&path))
}

/// What the panel gets back when it asks a registration what it provides.
///
/// `result` is `None` on exactly one path: the server is already running,
/// nothing usable was cached, and Hanger declined to start a second copy (see
/// [`cached_probe`]). Every other path — cache hit, successful handshake,
/// failed handshake — carries a `ProbeResult`, because a failure that
/// explains itself is an answer.
///
/// `verified_at` is when the answer was *learned*, not when it was fetched
/// from the store: a row read back three days later must date as three days
/// old, or the panel's "verified 3d ago" becomes a lie the moment caching
/// starts working.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedProbeResponse {
    pub result: Option<crate::mcp::probe::ProbeResult>,
    pub verified_at: Option<i64>,
    pub from_cache: bool,
    /// Rule 2 stopped this: the server is running, so nothing was started.
    ///
    /// Not derivable from `result` alone, and that is the point. The caller's
    /// own snapshot of what is running can be stale or missing, so the panel
    /// can believe a server is stopped while the live process table says
    /// otherwise. When that happens the panel would have no way to know it had
    /// been declined, and would explain an empty block by saying nobody has
    /// asked yet — which is false, and hides the one thing worth saying.
    pub declined: bool,
    /// The description-bytes accounting of `result`; `None` exactly when
    /// `result` is.
    pub cost: Option<crate::mcp::probe::ToolCost>,
}

/// Answer from the store when the store can answer, and start the server only
/// when starting it is safe.
///
/// The panel calls this on open, for every launch spec it shows, which is why
/// two rules bound it. Neither is an optimisation.
///
/// 1. **A fresh row is served and nothing is spawned.** `mcp::freshness`
///    decides fresh: an unchanged launch mtime beats an expired TTL, a
///    changed one beats a live TTL, and where there is no path to stat the
///    seven-day default decides alone.
/// 2. **A stale or missing row is NOT re-probed while the server is
///    running.** Probing means starting a real second copy of a third-party
///    server. `anthropics/claude-code#40220` documents a Telegram MCP whose
///    long-polling permits one connection per bot token, where the second
///    instance steals the connection and kills the first session;
///    `google_workspace_mcp#546` is the same class over an OAuth callback
///    port. Opening a panel must not end someone's session. Whatever is
///    cached is rendered, and asking again is left to the user.
///
/// `force` is that user, and it overrides both. `running` is supplied by the
/// caller rather than recomputed here: the panel is already rendering
/// `running · pid N` from `get_mcp_processes`, and a spawn decision that
/// contradicts what is on screen would be worse than the process-table
/// refresh it saves. It is a plain `bool`, not an `Option`, so a caller that
/// omits it fails to deserialise rather than defaulting to "stopped".
///
/// `now_ms` is a parameter for the same reason `freshness::verdict`'s is: the
/// whole decision matrix is then testable without sleeping.
///
/// A failed handshake replaces a stale success in the store rather than
/// leaving the old tool list in place. The list would be a lie about a server
/// that no longer starts, and `put_probe_result` round-trips an error as an
/// error by design.
pub async fn cached_probe(
    db_path: &Path,
    server: &crate::mcp::dialect::McpServer,
    force: bool,
    running: bool,
    now_ms: i64,
) -> CachedProbeResponse {
    cached_probe_confirmed(db_path, server, force, running, now_ms, launch_is_running).await
}

/// Whether this exact launch is already running, according to the machine.
///
/// Delegates to `mcp::observe`, which compares against the RAW argv it already
/// holds. Going through `running_processes()` instead — the obvious-looking
/// version, and what this was — compares against the REDACTED line, so any
/// launch carrying a credential reads as not running and the spawn is
/// permitted. That is the exact shape of `anthropics/claude-code#40220`, the
/// issue Rule 2 cites. See `observe::launch_is_running` for the measurement.
fn launch_is_running(program: &str, argv: &[String]) -> bool {
    crate::mcp::observe::launch_is_running(program, argv)
}

/// [`cached_probe`] with the liveness check supplied, so the decision matrix
/// is testable without depending on what happens to be running on the machine
/// the tests are on.
pub async fn cached_probe_confirmed<F>(
    db_path: &Path,
    server: &crate::mcp::dialect::McpServer,
    force: bool,
    running: bool,
    now_ms: i64,
    still_running: F,
) -> CachedProbeResponse
where
    F: FnOnce(&str, &[String]) -> bool,
{
    let key = crate::mcp::probe::cache_key(
        &server.command,
        &server.args,
        &server.env_keys,
        server.project_root.as_deref(),
        &server.transport,
    );
    let current_mtime =
        crate::mcp::probe::launch_mtime_ms(&server.command, &server.args, &server.transport);
    let launch =
        crate::mcp::probe::probe_launch(&server.command, &server.args, &server.transport);

    // A dial starts no process, so Rule 2 has nothing to protect and the
    // caller's `running` never applies to it. Saying so here rather than
    // letting the flag fall through matters twice: a remote server is never
    // wrongly declined, and it never waits on an answer about a process it
    // does not have.
    let spawns = matches!(launch, crate::mcp::probe::ProbeLaunch::Spawn { .. });

    if !force {
        // A store error reads as "nothing cached": the cache is an
        // accelerator, and a panel that refuses to answer because SQLite
        // hiccuped is worse than one that asks the server again.
        let cached = crate::preferences::get_probe_result(db_path, &key).ok().flatten();
        let fresh = cached.as_ref().is_some_and(|c| {
            crate::mcp::freshness::verdict(
                c.verified_at,
                now_ms,
                c.ttl_ms,
                c.launch_mtime,
                current_mtime,
            ) == crate::mcp::freshness::Freshness::Fresh
        });

        // Rule 1 first, and on its own: a fresh row is the answer whatever is
        // running, and costs nothing to give.
        if let (true, Some(c)) = (fresh, cached.as_ref()) {
            return CachedProbeResponse {
                result: Some(c.result.clone()),
                verified_at: Some(c.verified_at),
                from_cache: true,
                declined: false,
                cost: Some(crate::mcp::probe::tool_cost(&c.result)),
            };
        }

        // Rule 2. `running` is the caller's snapshot and is trusted only in
        // the direction that declines — a caller saying "it is running" costs
        // nothing to believe. Saying "it is stopped" is the direction that
        // ends in a spawn, and a snapshot can be missing (the scan failed or
        // has not run) or old (a host started the server since it was taken).
        // Both read as stopped, and the servers that cannot survive a second
        // copy are the long-lived ones most likely to have started since. So
        // that direction is confirmed against the live process table, at 61ms,
        // only on the path that was about to start a process anyway.
        let declined = spawns
            && match &launch {
                crate::mcp::probe::ProbeLaunch::Spawn { program, argv } => {
                    running || still_running(program, argv)
                }
                crate::mcp::probe::ProbeLaunch::Dial { .. } => false,
            };

        if declined {
            return match cached {
                Some(c) => {
                    let cost = Some(crate::mcp::probe::tool_cost(&c.result));
                    CachedProbeResponse {
                        result: Some(c.result),
                        verified_at: Some(c.verified_at),
                        from_cache: true,
                        declined: true,
                        cost,
                    }
                }
                // Nothing to give and no safe way to get it. The panel says
                // why and offers the re-check.
                None => CachedProbeResponse {
                    result: None,
                    verified_at: None,
                    from_cache: false,
                    declined: true,
                    cost: None,
                },
            };
        }
    }

    // 20s is generous for a handshake and short enough that a wedged server
    // does not look like a frozen panel.
    let timeout = std::time::Duration::from_secs(20);
    let result = match launch {
        crate::mcp::probe::ProbeLaunch::Dial { url } => {
            crate::mcp::probe::probe_http(&url, timeout).await
        }
        crate::mcp::probe::ProbeLaunch::Spawn { program, argv } => {
            crate::mcp::probe::probe(&program, &argv, timeout).await
        }
    };

    // `ttl_ms`/`cache_scope` are `None` because no server sends them: they
    // arrived in the MCP 2026-07-28 revision and `probe.rs` does not read
    // them. NULL is what makes `verdict` fall back to its seven-day default,
    // which is the intended path, not a gap.
    //
    // A failure is written like any other answer, and that cuts both ways: a
    // network blip on a dial, or an EADDRINUSE from a port already held,
    // replaces a good tool list and then reads as FRESH for the full seven
    // days. It is recoverable — the re-check forces past it — but nothing
    // expires it on its own, and the asymmetry is deliberate rather than
    // overlooked: keeping the old list would state a tool surface for a server
    // that no longer starts, which is the more dangerous of the two lies.
    let _ = crate::preferences::put_probe_result(db_path, &key, &result, None, None, current_mtime);

    let cost = Some(crate::mcp::probe::tool_cost(&result));
    CachedProbeResponse {
        result: Some(result),
        verified_at: Some(now_ms),
        from_cache: false,
        declined: false,
        cost,
    }
}

/// The panel's own question: what does this registration provide?
///
/// Unlike `mcp_probe` this does not always start anything — see
/// [`cached_probe`] for the two rules. `Err` means the key matched no
/// registration; a failed handshake is `Ok` with the reason inside
/// `result.error`, as before.
#[tauri::command]
async fn mcp_cached_probe(
    app: AppHandle,
    registration_key: String,
    force: bool,
    running: bool,
) -> Result<CachedProbeResponse, String> {
    let db_path = get_db_path(&app);
    let registration = crate::mcp::discover::resolve_registration(&registration_key)?;
    Ok(probe_and_index(&db_path, &registration_key, &registration, force, running, now_ms()).await)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// [`cached_probe`] for one registration, and then what follows every
/// answer: the palette's tool rows for that registration are replaced with
/// the answer's.
///
/// Two callers, so that neither can ask a server and leave the palette
/// behind: `mcp_cached_probe` (the panel, one registration) and
/// `mcp::switch::ops::measure_for` (an engine's switched-on servers, one
/// after another). `registration_key` is the key the rows are stored under:
/// `RegistrationKey::new(config_path, server_name)`.
pub async fn probe_and_index(
    db_path: &Path,
    registration_key: &str,
    registration: &crate::mcp::discover::Registration,
    force: bool,
    running: bool,
    now_ms: i64,
) -> CachedProbeResponse {
    let response = cached_probe(db_path, &registration.server, force, running, now_ms).await;
    // Cached or fresh, the answer is the tool list the palette should see.
    if let Some(result) = &response.result {
        if let Err(e) = search::index_probe_tools(
            db_path,
            registration_key,
            &registration.server.name,
            &registration.config_path,
            &result.tools,
        ) {
            log::warn!("search index not updated for {}: {}", registration_key, e);
        }
    }
    response
}

/// Where a switch reads and writes: the home and the system root discovery
/// reads, and Hanger's own two folders under the app's data directory,
/// `switch/backups` and `switch/stash`.
///
/// The data directory is found as [`get_db_path`] finds it, with the same
/// fallback. If it cannot be resolved the two folders come out relative, and
/// nothing is written to them: `mcp::switch::apply` and `mcp::switch::vendor`
/// each refuse a folder whose path is not absolute.
fn switch_places(app: &AppHandle) -> mcp::switch::ops::SwitchPlaces {
    mcp::switch::ops::SwitchPlaces::under(scanner::get_home_dir(), std::path::PathBuf::from("/"), &app_data_dir(app))
}

/// Claude Code's `claude`, found the way the user's terminal finds it.
///
/// Only for an engine that is switched through it. The search path comes from
/// the user's login shell and can take seconds the first time it is asked
/// for, which a switch of a Codex or Gemini CLI server has no reason to wait
/// on; for those the answer is "no command", and nothing asks for one.
async fn claude_cli_for(engine_id: &str) -> mcp::switch::ops::ClaudeCli {
    if !mcp::switch::ops::uses_claude_cli(engine_id) {
        return mcp::switch::ops::ClaudeCli { program: None, path_env: String::new() };
    }
    let path_env = engine_status::resolve::search_path().await;
    mcp::switch::ops::ClaudeCli {
        program: cli_program(engine_id, &path_env),
        path_env,
    }
}

/// The engine's CLI as P7's table names it, found on `path_env`.
fn cli_program(engine_id: &str, path_env: &str) -> Option<std::path::PathBuf> {
    engine_status::resolve::resolve_in(engine_status::clis::cli_for(engine_id)?.bin, path_env)
}

/// One engine's MCP servers: which are switched on, which Hanger can switch,
/// and what the switched-on ones cost by the probe cache's estimate.
///
/// Reads config files and the probe cache. Starts nothing: a server nobody
/// has asked yet comes back unmeasured. An id that is no engine's gives an
/// empty context. `project` is a linked repository's path as
/// `get_linked_directories` gives it: the context is then that repository's,
/// and one that is not linked is `Err("not_found")`. `async` for the reason
/// `get_mcp_servers` gives: the body reads files, and a plain sync command
/// runs on the main thread.
#[tauri::command]
async fn get_engine_context(
    app: AppHandle,
    engine_id: String,
    project: Option<String>,
) -> Result<mcp::switch::context::EngineContext, String> {
    let db_path = get_db_path(&app);
    let places = switch_places(&app);
    let probe = |launch: &str| mcp::switch::ops::cached_measure(&db_path, launch);
    Ok(match known_project(&app, project)? {
        Some(project) => mcp::switch::ops::context_in(&places, &engine_id, &project, probe).await,
        None => {
            let mut ctx = mcp::switch::ops::context_for(&places, &engine_id, probe);
            fold_claude_skills(&app, [&mut ctx]).await;
            ctx
        }
    })
}

/// The linked repository `project` names, if one was named. A path that is
/// none of the linked ones is `"not_found"`, never an echo of the path.
fn known_project(
    app: &AppHandle,
    project: Option<String>,
) -> Result<Option<mcp::switch::project::KnownProject>, String> {
    let Some(candidate) = project else { return Ok(None) };
    // A store failure is "not_found" too: its text can name the database path, and the
    // user's effect is the same, Hanger cannot resolve the repository.
    let roots = get_store(app)
        .ok()
        .and_then(|store| store.get_linked_directories().ok())
        .ok_or_else(|| "not_found".to_string())?;
    mcp::switch::project::KnownProject::among(&candidate, &roots)
        .map(Some)
        .ok_or_else(|| "not_found".to_string())
}

/// Every engine's MCP context from one discovery pass: what
/// `get_engine_context` gives for each engine that has a server, in the order
/// discovery first found each (`mcp::switch::ops::contexts_for`). The
/// webview's one copy of the contexts is read from this once per scan.
///
/// With `project`, the engines with an item in that repository, as for
/// `get_engine_context`.
///
/// Reads config files and the probe cache, and starts nothing, as
/// `get_engine_context` does. `async` for the same reason.
#[tauri::command]
async fn get_engine_contexts(
    app: AppHandle,
    project: Option<String>,
) -> Result<Vec<mcp::switch::context::EngineContext>, String> {
    let db_path = get_db_path(&app);
    let places = switch_places(&app);
    let probe = |launch: &str| mcp::switch::ops::cached_measure(&db_path, launch);
    Ok(match known_project(&app, project)? {
        Some(project) => mcp::switch::ops::contexts_in(&places, &project, probe).await,
        None => {
            let mut contexts = mcp::switch::ops::contexts_for(&places, probe);
            fold_claude_skills(&app, &mut contexts).await;
            contexts
        }
    })
}

/// The engines the add form offers: each first-cut engine Hanger detects,
/// whether or not it has a server yet (`mcp::switch::ops::add_targets`).
/// `get_engine_contexts` lists only engines with a server, so a fresh machine
/// could not add its first. With `project` (a linked repository), each target
/// also says whether git tracks that engine's file there
/// (`add_targets_in`); a path that is no linked repository leaves every engine
/// that could write there offered and none read as tracked
/// (`add_targets_unresolved`): the write refuses with its own reason. Reads
/// folders and runs `git ls-files`, writes nothing.
#[tauri::command]
async fn get_mcp_add_targets(app: AppHandle, project: Option<String>) -> Vec<mcp::switch::ops::AddTarget> {
    let detected: std::collections::HashSet<String> = scanner::get_global_agents().into_iter().map(|a| a.id).collect();
    match known_project(&app, project) {
        Ok(Some(known)) => mcp::switch::ops::add_targets_in(&detected, &known).await,
        Ok(None) => mcp::switch::ops::add_targets(&detected),
        Err(_) => mcp::switch::ops::add_targets_unresolved(&detected),
    }
}

/// The mock provider's origin, set by whoever drives a debug build for a
/// screenshot (plan decision 6). It is a separate item so the release build has
/// no trace of the variable's name; a test pins that. Only a loopback `http`
/// origin counts (`wire::loopback_origin`); any other value is ignored, so the
/// real providers are used and a key can never be sent to a host of the
/// variable's choosing.
#[cfg(debug_assertions)]
fn mock_provider() -> Option<String> {
    std::env::var("HANGER_AI_MOCK_PROVIDER").ok().and_then(|url| agent::wire::loopback_origin(&url))
}

#[cfg(not(debug_assertions))]
fn mock_provider() -> Option<String> {
    None
}

/// `HANGER_DEV_FOCUS=1` gives a debug build the focus-taking launch a release
/// build has (`dev_icon::launch_focus`). Its own item for the reason
/// `mock_provider` is: the release build holds no trace of the name.
#[cfg(debug_assertions)]
fn dev_focus_override() -> bool {
    std::env::var("HANGER_DEV_FOCUS").as_deref() == Ok("1")
}

#[cfg(not(debug_assertions))]
fn dev_focus_override() -> bool {
    false
}

/// `HANGER_DEV_NO_KEYCHAIN=1` makes a debug build skip the Keychain for provider
/// keys (`dev_icon::skip_keychain`). Its own item for the reason
/// `mock_provider` is: the release build holds no trace of the name.
#[cfg(debug_assertions)]
fn dev_no_keychain_override() -> bool {
    std::env::var("HANGER_DEV_NO_KEYCHAIN").as_deref() == Ok("1")
}

#[cfg(not(debug_assertions))]
fn dev_no_keychain_override() -> bool {
    false
}

/// Where the provider keys are kept: the Keychain, or in a mock run memory that
/// every command shares, so a mock run never reaches the Keychain. A debug build
/// with the skip override holds nothing instead (`keystore::NoKeychain`).
fn key_store() -> std::sync::Arc<dyn agent::keystore::KeyStore> {
    static STORE: std::sync::OnceLock<std::sync::Arc<dyn agent::keystore::KeyStore>> = std::sync::OnceLock::new();
    STORE
        .get_or_init(|| match mock_provider() {
            Some(_) => std::sync::Arc::new(agent::keystore::MemoryStore::default()),
            None if dev_icon::skip_keychain(cfg!(debug_assertions), dev_no_keychain_override()) => {
                std::sync::Arc::new(agent::keystore::NoKeychain)
            }
            None => std::sync::Arc::new(agent::keystore::KeychainStore),
        })
        .clone()
}

/// Each provider's origin (all of them the mock's, in a mock run) and the key store.
fn providers() -> agent::run::Providers {
    match mock_provider() {
        // A mock run may ask the login shell whether a key is there, never for its value: that key would go to the mock's origin.
        Some(url) => {
            let mut mock = agent::run::Providers::all_at(&url, key_store());
            mock.shell_keys = false;
            mock
        }
        None => agent::run::Providers::new(key_store()),
    }
}

/// Where an agent run happens: Hanger's places, the login shell and its PATH.
async fn agent_config(app: &AppHandle) -> Result<agent::run::RunConfig, String> {
    Ok(agent::run::RunConfig {
        places: server_places(app),
        app_exe: std::env::current_exe().map_err(|_| "no_executable".to_string())?,
        shell: engine_status::resolve::login_shell(std::env::var("SHELL").ok().as_deref()),
        path_env: engine_status::resolve::search_path().await,
        timeout: agent::run::RUN_TIMEOUT,
        providers: providers(),
    })
}

/// Where an agent run may search for skills: GitHub, through the person's own `gh`.
fn skill_sources(path_env: &str) -> Vec<Box<dyn skill_source::SearchSource>> {
    let gh = vendor_cli::Cli { program: engine_status::resolve::resolve_in("gh", path_env), path_env: path_env.to_string() };
    vec![Box::new(skill_source::sources::Github::new(gh))]
}

/// Starts one run, in `thread_id`'s thread when one is given, and returns its id; its events arrive on `on_event`. `Err` is a code.
#[tauri::command]
async fn start_agent_run(
    app: AppHandle,
    runs: tauri::State<'_, agent::run::Runs>,
    subject: agent::run::Subject,
    question: String,
    thread_id: Option<String>,
    on_event: tauri::ipc::Channel<agent::event::AgentEvent>,
) -> Result<String, String> {
    let cfg = agent_config(&app).await?;
    let sources = skill_sources(&cfg.path_env);
    let prepared = agent::run::prepare_with_installer(&cfg, runs.inner(), subject, &question, thread_id.as_deref(), sources, agent::run::production_fetcher()).await?;
    let run_id = prepared.run_id().to_string();
    tauri::async_runtime::spawn(async move {
        prepared.run(move |event| drop(on_event.send(event))).await;
    });
    Ok(run_id)
}

/// Stops the live run, if it is `run_id`. Proposals it filed stay in the queue.
#[tauri::command]
fn cancel_agent_run(runs: tauri::State<'_, agent::run::Runs>, run_id: String) -> Result<(), String> {
    if runs.cancel(&run_id) { Ok(()) } else { Err("not_running".to_string()) }
}

/// The history list: the newest 30 threads that have a title, newest first (`agent::thread::list`).
#[tauri::command]
async fn list_agent_threads(app: AppHandle) -> Vec<agent::thread::ThreadSummary> {
    agent::thread::list(&server_places(&app).agent_runs)
}

/// The skills Hanger installed itself, each with where it came from and whether its folder still has the bytes the install wrote
/// (`skill_source::records::source_rows`): the webview draws no gh Update for one of these, because gh would follow keys the skill
/// carries, and offers Hanger's own Update instead.
#[tauri::command]
async fn get_skill_sources(app: AppHandle) -> Vec<skill_source::records::SourceRow> {
    skill_source::records::source_rows(&skill_source::records::records_dir(&app_data_dir(&app)), &skill_places(&app).store)
}

/// The person's Update of a skill Hanger installed (`skill_source::update::propose`): files an install with `update_of` set, or says
/// it is up to date. The person's command only: the Agent has no tool for it (`skill_update_propose_tests`). `Err` is a code.
#[tauri::command]
async fn propose_skill_update(app: AppHandle, name: String) -> Result<skill_source::update::Outcome, String> {
    skill_source::update::propose_on_github(&server_places(&app), &name, now_ms()).await
}

/// One file of a waiting install, for its card: the first 200 lines, or every line when `full`
/// (`mcp_server::approve::install_file`). The webview's command, which nothing the Agent runs calls. `Err` is a code.
#[tauri::command(async)]
fn read_install_file(app: AppHandle, proposal_id: String, path: String, full: bool) -> Result<mcp_server::approve::FileText, String> {
    mcp_server::approve::install_file(&server_places(&app), &proposal_id, &path, full, now_ms())
}

/// One thread's turns, oldest first. `Err` is `bad_thread` for an id that is not a uuid.
#[tauri::command]
async fn get_agent_thread(app: AppHandle, thread_id: String) -> Result<Vec<agent::thread::ThreadTurn>, String> {
    agent::thread::turns(&server_places(&app).agent_runs, &thread_id)
}

/// Saves the key the person typed for `provider` in the Keychain. This is the
/// one command that takes a secret in: nothing sends one back, and `Err` is a
/// code (`unknown_provider`, `empty_key`, `key_too_long`, `keychain_unavailable`),
/// never text from the platform or the value. `async` so a Keychain prompt does
/// not hold the main thread.
#[tauri::command]
async fn set_ai_key(provider: String, key: String) -> Result<(), String> {
    agent::key::save_key(&*key_store(), &provider, &key)
}

/// Removes the saved key for `provider`. A key that is not there is `Ok`. It
/// does not touch a key in the person's shell.
#[tauri::command]
async fn clear_ai_key(provider: String) -> Result<(), String> {
    agent::key::clear_key(&*key_store(), &provider)
}

/// Where each provider's key comes from: the Keychain, the login shell or
/// nowhere. Never the key. Asks the login shell once for the providers the
/// Keychain lacks, so it takes a moment.
#[tauri::command]
async fn get_ai_key_status() -> Vec<agent::key::AiKeyStatus> {
    let shell = engine_status::resolve::login_shell(std::env::var("SHELL").ok().as_deref());
    providers()
        .key_status(&shell, engine_status::version::COMMAND_TIMEOUT)
        .await
        .into_iter()
        .map(|(provider, state)| agent::key::AiKeyStatus { provider, state })
        .collect()
}

/// Where each provider's key comes from, asked of the Keychain and then the login shell once.
async fn ai_key_states() -> Vec<(agent::keystore::Provider, agent::key::KeySource)> {
    let shell = engine_status::resolve::login_shell(std::env::var("SHELL").ok().as_deref());
    providers().key_status(&shell, engine_status::version::COMMAND_TIMEOUT).await
}

/// The store holding the provider and model picks; `Err` is `settings_unreadable`.
fn agent_prefs(app: &AppHandle) -> Result<PreferencesStore, String> {
    get_store(app).map_err(|_| "settings_unreadable".to_string())
}

/// The chat models `provider` offers and the one in force: the stored pick if
/// the provider still lists it, else the default by name (stored now). Asks the
/// provider with the saved key or the shell's; the key goes in one request
/// header and nowhere else. `Err` is a code: `unknown_provider`, `no_key`,
/// `authentication_failed`, `rate_limited`, `provider_error`, `unreachable`,
/// `settings_unreadable`.
#[tauri::command]
async fn list_ai_models(app: AppHandle, provider: String) -> Result<agent::models::ModelChoices, String> {
    let provider = agent::keystore::Provider::parse(&provider).ok_or("unknown_provider")?;
    let shell = engine_status::resolve::login_shell(std::env::var("SHELL").ok().as_deref());
    let providers = providers();
    let (key, _) = providers.key(&shell, provider, engine_status::version::COMMAND_TIMEOUT).await.ok_or("no_key")?;
    agent::models::model_choices(&agent_prefs(&app)?, provider, providers.base(provider), &key).await
}

/// Stores the model the person picked for `provider`. `Err` is `unknown_provider`,
/// `invalid_model` or `settings_unreadable`.
#[tauri::command]
fn set_ai_model(app: AppHandle, provider: String, model: String) -> Result<(), String> {
    agent::models::set_model(&agent_prefs(&app)?, &provider, &model)
}

/// Remembers which provider the Ask bar runs. Only one that has a key:
/// `Err` is `unknown_provider`, `no_key` or `settings_unreadable`.
#[tauri::command]
async fn set_agent_provider(app: AppHandle, provider: String) -> Result<(), String> {
    agent::models::set_provider(&agent_prefs(&app)?, &ai_key_states().await, &provider)
}

/// What the Ask bar needs to know before it asks: each provider's key
/// source and stored model, the provider a run would use, and whether a run is
/// live. Never a key. Asks the login shell once, so it takes a moment.
#[tauri::command]
async fn get_agent_setup(app: AppHandle, runs: tauri::State<'_, agent::run::Runs>) -> Result<agent::models::AgentSetup, String> {
    agent::models::agent_setup(&agent_prefs(&app)?, &ai_key_states().await, runs.is_live())
}

/// Every engine CLI's status: installed, version, how it was installed, sign-in,
/// the newest published version and settings health.
///
/// Runs each installed CLI's `--version` and sign-in command, at most
/// `COMMAND_TIMEOUT` each. `force_check` asks npm now (one GET per installed
/// CLI that has a package) unless the `engine_update_checks` preference is
/// `"off"`; otherwise the reply carries the cached answer. `Err` is a fixed
/// message: no path, no output of a command.
#[tauri::command]
async fn get_engine_status(app: AppHandle, force_check: bool) -> Result<engine_status::status::EngineStatusReply, String> {
    use engine_status::{latest, status};
    let store = get_store(&app).map_err(|_| "the store could not be read".to_string())?;
    let path_env = engine_status::resolve::search_path().await;
    let checks_on = latest::checks_on(&store);
    if force_check && checks_on {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        // This path does not take `spawn_daily`'s in-flight flag, so it can overlap a
        // background check and make one duplicate request; that is harmless.
        latest::check_all(&store, latest::NPM_BASE, &status::check_targets(&path_env), now_ms, true).await;
    }
    let engines = status::gather(&scanner::get_home_dir(), &path_env, engine_status::version::COMMAND_TIMEOUT, |id| {
        latest::read_cache(&store, id)
    })
    .await;
    Ok(status::EngineStatusReply { engines, checks_on })
}

/// Switch one MCP server off or on for one engine.
///
/// `key` is an item's `key` from that engine's context, and is accepted only
/// if it still is one (`mcp::switch::ops`, "A key is not a path"). `Err` is a
/// `SwitchFailure` code such as `"changed_since_read"`, and nothing else: no
/// path, no text from a file, nothing a command printed. With `project`, `key`
/// is an item of that repository's context and the reply carries that
/// context; a path that is not a linked repository is `"not_found"`.
#[tauri::command]
async fn set_mcp_server_enabled(
    app: AppHandle,
    engine_id: String,
    key: String,
    enabled: bool,
    project: Option<String>,
) -> Result<mcp::switch::ops::SwitchReply, String> {
    let db_path = get_db_path(&app);
    let known = known_project(&app, project)?;
    let cli = claude_cli_for(&engine_id).await;
    let target = match &known {
        Some(project) => mcp::switch::ops::Target::InProject { project, key: &key },
        None => mcp::switch::ops::Target::Machine { key: &key },
    };
    let reply = mcp::switch::ops::set_enabled_at(&switch_places(&app), &cli, &engine_id, target, enabled, |launch| {
        mcp::switch::ops::cached_measure(&db_path, launch)
    })
    .await;
    mcp_server::approve::invalidate_previews();
    let mut reply = reply.map_err(|failure| failure.code().to_string())?;
    if known.is_none() {
        fold_claude_skills(&app, [&mut reply.context]).await;
    }
    Ok(reply)
}

/// Take back one switch, by the `receipt_id` its reply carried. The reply to
/// this carries a receipt id of its own, which undoes the Undo.
///
/// `Err` is a `SwitchFailure` code, as for `set_mcp_server_enabled`, which
/// also says what `project` does.
#[tauri::command]
async fn undo_mcp_switch(
    app: AppHandle,
    engine_id: String,
    receipt_id: String,
    project: Option<String>,
) -> Result<mcp::switch::ops::SwitchReply, String> {
    let db_path = get_db_path(&app);
    let known = known_project(&app, project)?;
    let cli = claude_cli_for(&engine_id).await;
    let reply = mcp::switch::ops::undo_at(&switch_places(&app), &cli, &engine_id, known.as_ref(), &receipt_id, |launch| {
        mcp::switch::ops::cached_measure(&db_path, launch)
    })
    .await;
    mcp_server::approve::invalidate_previews();
    let mut reply = reply.map_err(|failure| failure.code().to_string())?;
    if known.is_none() {
        fold_claude_skills(&app, [&mut reply.context]).await;
    }
    Ok(reply)
}

/// Search the official MCP Registry. `Err` is a `RegistryError` code
/// (`"registry_unreachable"`, `"registry_bad_status"`, `"registry_unparseable"`)
/// and nothing else. With `get_mcp_registry_entry`, the only network calls
/// among the six. This one sends the path `/v0.1/servers`, `search`, `version=latest`,
/// `limit=30`, `cursor` when given, and the User-Agent `Hanger`.
#[tauri::command]
async fn search_mcp_registry(
    query: String,
    cursor: Option<String>,
) -> Result<mcp::official_registry::RegistrySearch, String> {
    mcp::official_registry::search(mcp::official_registry::REGISTRY_BASE, &query, cursor.as_deref())
        .await
        .map_err(|error| error.code().to_string())
}

/// One exact Registry version as the add form's fill. A network call: it sends
/// the encoded name and version in the path and the User-Agent `Hanger`. `Err` is a
/// `RegistryRefusal` code (`"not_exact_version"`, ...) or a `RegistryError` code.
#[tauri::command]
async fn get_mcp_registry_entry(
    registry_name: String,
    version: String,
) -> Result<mcp::switch::entry::NewServer, String> {
    match mcp::official_registry::entry(mcp::official_registry::REGISTRY_BASE, &registry_name, &version).await {
        Ok(Ok(server)) => Ok(server),
        Ok(Err(refusal)) => Err(refusal.code().to_string()),
        Err(error) => Err(error.code().to_string()),
    }
}

/// A server of this machine as the add form's fill: its launch and references,
/// and the names (never the values) of the literals a copy carries. `from_key`
/// is a registration key. `Err` is a `SwitchFailure` code.
#[tauri::command]
fn get_mcp_server_entry(app: AppHandle, from_key: String) -> Result<mcp::switch::ops::EntryFill, String> {
    mcp::switch::ops::entry_fill_for_key(&switch_places(&app), &from_key).map_err(|failure| failure.code().to_string())
}

/// Judge a parsed server entry before it is written, for each first-cut engine at one scope: each field
/// the judge refuses, what Needs review would say, and per engine whether the writer would take it or
/// what stops it. `project` is as for `add_mcp_server` (an unlinked path is `"not_found"`); `copy_from`
/// makes a copy's literals count. Reads config files and trust lists, resolves the engine command's
/// path and runs `git ls-files`; writes nothing and starts no engine. `Err` is a `SwitchFailure` code.
/// The reply carries codes, field names and engine ids, and none of the text it was sent.
#[tauri::command]
async fn check_new_server(
    app: AppHandle,
    server: mcp::switch::entry::NewServer,
    project: Option<String>,
    copy_from: Option<String>,
) -> Result<mcp::switch::ops::NewServerCheck, String> {
    let known = known_project(&app, project)?;
    let cli = claude_cli_for("claude-code").await;
    mcp::switch::ops::check_for_add(mcp::registry::ENTRY_WRITES, &switch_places(&app), &cli, known.as_ref(), &server, copy_from.as_deref())
        .await
        .map_err(|failure| failure.code().to_string())
}

/// Declare a new server for one engine. `Err` is a `SwitchFailure` code.
/// With `project` (a linked repository; no match is `"not_found"`), the server
/// goes in that repository's own Codex or Gemini CLI file, and only when git
/// does not track it. `copy_from` (a registration key) also carries that
/// server's non-secret literal values, file to file; a secret one is
/// `"secret_in_entry"`.
#[tauri::command]
async fn add_mcp_server(
    app: AppHandle,
    engine_id: String,
    server: mcp::switch::entry::NewServer,
    project: Option<String>,
    copy_from: Option<String>,
) -> Result<mcp::switch::ops::SwitchReply, String> {
    let db_path = get_db_path(&app);
    let known = known_project(&app, project)?;
    let cli = claude_cli_for(&engine_id).await;
    let reply = mcp::switch::ops::add_copying(&switch_places(&app), &cli, &engine_id, known.as_ref(), server, copy_from.as_deref(), |launch| {
        mcp::switch::ops::cached_measure(&db_path, launch)
    })
    .await;
    mcp_server::approve::invalidate_previews();
    let mut reply = reply.map_err(|failure| failure.code().to_string())?;
    if known.is_none() {
        fold_claude_skills(&app, [&mut reply.context]).await;
    }
    Ok(reply)
}

/// Remove one declared server (`key` as for `set_mcp_server_enabled`) from one
/// engine. `Err` is a `SwitchFailure` code. `project` is as for `add_mcp_server`.
#[tauri::command]
async fn remove_mcp_server(
    app: AppHandle,
    engine_id: String,
    key: String,
    project: Option<String>,
) -> Result<mcp::switch::ops::SwitchReply, String> {
    let db_path = get_db_path(&app);
    let known = known_project(&app, project)?;
    let cli = claude_cli_for(&engine_id).await;
    let reply = mcp::switch::ops::remove_at(&switch_places(&app), &cli, &engine_id, known.as_ref(), &key, |launch| {
        mcp::switch::ops::cached_measure(&db_path, launch)
    })
    .await;
    mcp_server::approve::invalidate_previews();
    let mut reply = reply.map_err(|failure| failure.code().to_string())?;
    if known.is_none() {
        fold_claude_skills(&app, [&mut reply.context]).await;
    }
    Ok(reply)
}

/// Ask each of one engine's switched-on servers what it provides, one at a
/// time, and return the context with those answers in it.
///
/// The only one of the four that can start a server, and only on request. It
/// starts none that is switched off, none that has a fresh answer in the
/// store, and none that is already running ([`cached_probe`]'s two rules).
#[tauri::command]
async fn measure_engine_context(
    app: AppHandle,
    engine_id: String,
) -> Result<mcp::switch::context::EngineContext, String> {
    let db_path = get_db_path(&app);
    let mut ctx = mcp::switch::ops::measure_for(&switch_places(&app), &engine_id, &db_path, now_ms()).await;
    fold_claude_skills(&app, [&mut ctx]).await;
    Ok(ctx)
}

/// The servers Hanger is keeping while they are switched off for Claude Code,
/// for the MCP servers list to show beside its rows.
///
/// A kept server is declared in no file, so it is not one of `get_mcp_servers`'
/// rows and not in any figure `get_asset_counts` returns: putting it in a row
/// would show a row the header above the list does not count. It comes back
/// here instead, with a count of its own. Reads the stash and config files;
/// writes nothing and starts nothing. No stash, or nothing in it, is an empty
/// report, not an error. `(async)` for the reason `get_mcp_servers` gives.
#[tauri::command(async)]
fn get_kept_off_servers(app: AppHandle) -> Result<mcp::switch::ops::KeptOff, String> {
    Ok(mcp::switch::ops::kept_off_for(&switch_places(&app)))
}

/// Where the skill switch reads and writes: the home, the global store
/// `~/.agents/skills` as spelled (links are matched against it and its
/// canonical form, as `scanner` matches roots), Hanger's keep
/// `<app data dir>/kept/skills`, and Hanger's store.
///
/// The data directory is found as [`get_db_path`] finds it, with the same
/// fallback. If it cannot be resolved the keep comes out relative, and
/// nothing is written to it: `skill_switch::keep` refuses a keep whose path
/// is not absolute.
fn skill_places(app: &AppHandle) -> skill_switch::ops::SkillPlaces {
    let data_dir = app.path().app_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    skill_switch::ops::SkillPlaces::under(scanner::get_home_dir(), &data_dir)
}

/// The linked projects, whose skills folders the switch searches for links.
/// None, when the store cannot be read: the switch still runs, and finds the
/// links in every other place.
fn skill_switch_projects(app: &AppHandle) -> Vec<PathBuf> {
    get_store(app)
        .and_then(|store| store.get_linked_directories().map_err(|e| e.to_string()))
        .map(|dirs| dirs.into_iter().map(PathBuf::from).collect())
        .unwrap_or_default()
}

/// The switch for one skill: its key, or why it has none. `None` for a path
/// that is not in the global store. Reads metadata and the store; writes
/// nothing. The one skill command that takes a path, because it only reads.
/// `(async)` for the reason `get_mcp_servers` gives.
#[tauri::command(async)]
fn get_skill_switch(
    app: AppHandle,
    skill_path: String,
) -> Result<Option<skill_switch::ops::SkillSwitchInfo>, String> {
    Ok(skill_switch::ops::switch_info_for(&skill_places(&app), Path::new(&skill_path)))
}

/// Switch a store skill off (`skill:<name>`, `false`) or a kept one back on
/// (`kept-skill:<uuid>`, `true`). `Err` is a `SkillSwitchFailure` code such
/// as `"already_there"`, and nothing else.
#[tauri::command(async)]
fn set_skill_enabled(
    app: AppHandle,
    key: String,
    enabled: bool,
) -> Result<skill_switch::ops::SkillSwitchReply, String> {
    let reply = skill_switch::ops::set_enabled_for(&skill_places(&app), &skill_switch_projects(&app), &key, enabled);
    mcp_server::approve::invalidate_previews();
    reply.map_err(|failure| failure.code().to_string())
}

/// Take back one skill switch, by the `receipt_id` its reply carried. The
/// reply carries a receipt id of its own, which undoes the Undo. `Err` is a
/// `SkillSwitchFailure` code.
#[tauri::command(async)]
fn undo_skill_switch(
    app: AppHandle,
    receipt_id: String,
) -> Result<skill_switch::ops::SkillSwitchReply, String> {
    let reply = skill_switch::ops::undo_for(&skill_places(&app), &skill_switch_projects(&app), &receipt_id);
    mcp_server::approve::invalidate_previews();
    reply.map_err(|failure| failure.code().to_string())
}

/// The skills Hanger is keeping while they are switched off, with the count
/// the "Switched off" group shows. Reads the keep; writes nothing.
#[tauri::command(async)]
fn get_kept_skills(app: AppHandle) -> Result<skill_switch::ops::KeptSkills, String> {
    Ok(skill_switch::ops::kept_for(&skill_places(&app)))
}

/// Every write Hanger made to an engine's configuration, and the servers and
/// skills it keeps switched off, newest first. Reads; writes nothing.
#[tauri::command(async)]
fn get_recent_changes(app: AppHandle) -> Result<recent::RecentChanges, String> {
    Ok(recent::list(&switch_places(&app), &skill_places(&app)))
}

/// Take back one `file:<uuid>` change. `Err` is a `SwitchFailure` code.
#[tauri::command(async)]
fn undo_recent_change(app: AppHandle, receipt_id: String) -> Result<recent::RecentReply, String> {
    recent::undo(&switch_places(&app), &skill_places(&app), &receipt_id).map_err(|failure| failure.code().to_string())
}

/// Put back the copy a `file:<uuid>` change kept. `Err` is a `SwitchFailure` code.
#[tauri::command(async)]
fn restore_backup(app: AppHandle, receipt_id: String) -> Result<recent::RecentReply, String> {
    recent::restore(&switch_places(&app), &skill_places(&app), &receipt_id).map_err(|failure| failure.code().to_string())
}

/// Every saved profile, by name.
#[tauri::command(async)]
fn list_profiles(app: AppHandle) -> Vec<profiles::ProfileSummary> {
    profiles::list(&profiles::profiles_dir(&app_data_dir(&app)))
}

/// Save the machine's switchable servers under `name`. `Err` is a `ProfileError` code.
#[tauri::command(async)]
fn save_profile(app: AppHandle, name: String, replace: bool) -> Result<profiles::ProfileSummary, String> {
    let saved = profiles::save(&switch_places(&app), &profiles::profiles_dir(&app_data_dir(&app)), &name, replace, now_ms()).map_err(|e| e.code().to_string());
    mcp_server::approve::invalidate_previews();
    saved
}

/// Delete one saved profile. `Err` is a `ProfileError` code.
#[tauri::command(async)]
fn delete_profile(app: AppHandle, name: String) -> Result<(), String> {
    let deleted = profiles::delete(&profiles::profiles_dir(&app_data_dir(&app)), &name).map_err(|e| e.code().to_string());
    mcp_server::approve::invalidate_previews();
    deleted
}

/// What loading the saved profile `name` would change now. Writes nothing. `Err` is a `ProfileError` code.
#[tauri::command(async)]
fn preview_profile(app: AppHandle, name: String, everything_else_off: bool) -> Result<profiles::ProfilePlan, String> {
    profiles::preview(&switch_places(&app), &profiles::profiles_dir(&app_data_dir(&app)), &name, everything_else_off).map_err(|e| e.code().to_string())
}

/// Load the saved profile `name`, one switch at a time, stopping at the first
/// that fails. `Err` is a `ProfileError` code; a failed switch is in the reply.
#[tauri::command]
async fn load_profile(app: AppHandle, name: String, everything_else_off: bool) -> Result<profiles::ProfileLoad, String> {
    let db_path = get_db_path(&app);
    let data_dir = app_data_dir(&app);
    // A kept Claude Code server comes back through `claude`, so every load resolves it.
    let cli = claude_cli_for("claude-code").await;
    profiles::load(&switch_places(&app), &cli, &profiles::profiles_dir(&data_dir), &profiles::loads_dir(&data_dir), &name, everything_else_off, |launch| {
        mcp::switch::ops::cached_measure(&db_path, launch)
    })
    .await
    .map_err(|e| e.code().to_string())
}

/// Take back a load, or the Undo of one, by its `load_id`. The reply carries a
/// `load_id` of its own, which undoes the Undo. `Err` is a `ProfileError` code.
#[tauri::command]
async fn undo_profile_load(app: AppHandle, load_id: String) -> Result<profiles::ProfileLoad, String> {
    let db_path = get_db_path(&app);
    let cli = claude_cli_for("claude-code").await;
    profiles::undo_load(&switch_places(&app), &cli, &profiles::loads_dir(&app_data_dir(&app)), &load_id, |launch| {
        mcp::switch::ops::cached_measure(&db_path, launch)
    })
    .await
    .map_err(|e| e.code().to_string())
}

fn app_data_dir(app: &AppHandle) -> std::path::PathBuf {
    app.path().app_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
}

/// `gh` and the `PATH` it runs under: the same search path the engine probes
/// use. `program` is `None` when `gh` is not installed.
async fn gh_cli() -> vendor_cli::Cli {
    let path_env = engine_status::resolve::search_path().await;
    vendor_cli::Cli { program: engine_status::resolve::resolve_in("gh", &path_env), path_env }
}

/// Where Hanger keeps command receipts: `<app data dir>/commands`. Absolute,
/// or the writes refuse it (as `skill_places` does for the keep).
fn command_receipts(app: &AppHandle) -> PathBuf {
    let data_dir = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from("."));
    mcp::switch::apply::command_receipts_dir(&data_dir)
}

/// The skills `gh skill list` reports, and whether each is in the store. `Err`
/// is a `VendorFailure` code. `(async)` for the reason `get_mcp_servers` gives.
#[tauri::command(async)]
async fn get_gh_skills(app: AppHandle) -> Result<vendor_cli::gh_skill::GhSkills, String> {
    vendor_cli::gh_skill::list(&gh_cli().await, &skill_places(&app)).await.map_err(|f| f.code().to_string())
}

/// `gh skill update` for one installed skill, keeping a receipt. `Err` is a
/// `VendorFailure` code.
#[tauri::command(async)]
async fn update_gh_skill(app: AppHandle, name: String) -> Result<vendor_cli::gh_skill::GhUpdated, String> {
    vendor_cli::gh_skill::update(&gh_cli().await, &skill_places(&app), &command_receipts(&app), &name)
        .await
        .map_err(|f| f.code().to_string())
}

/// Claude Code's user-scope plugins and marketplaces, with each plugin's hooks
/// file and the cache folder. `claude plugin list` rewrites `~/.claude.json`,
/// so nothing calls this on scan: the pane reads it when opened. `Err` is a
/// `VendorFailure` code.
#[tauri::command(async)]
async fn get_claude_plugins() -> Result<vendor_cli::claude_plugin::Plugins, String> {
    vendor_cli::claude_plugin::plugins(&claude_plugin_cli().await, &scanner::get_home_dir()).await.map_err(|f| f.code().to_string())
}

/// `claude` and the `PATH` it runs under, resolved as the engine probes do.
async fn claude_plugin_cli() -> vendor_cli::Cli {
    let path_env = engine_status::resolve::search_path().await;
    let bin = engine_status::clis::cli_for("claude-code").map_or("claude", |c| c.bin);
    vendor_cli::Cli { program: engine_status::resolve::resolve_in(bin, &path_env), path_env }
}

/// Install, update, turn on or off, or uninstall one user-scope Claude Code
/// plugin, keeping a receipt. `Err` is a `VendorFailure` code.
#[tauri::command(async)]
async fn change_claude_plugin(
    app: AppHandle,
    id: String,
    verb: vendor_cli::claude_plugin::PluginVerb,
) -> Result<vendor_cli::claude_plugin::PluginChange, String> {
    vendor_cli::claude_plugin::change_plugin(&claude_plugin_cli().await, &scanner::get_home_dir(), &command_receipts(&app), verb, &id)
        .await
        .map_err(|f| f.code().to_string())
}

/// `claude plugin marketplace add`, keeping a receipt. `Err` is a `VendorFailure` code.
#[tauri::command(async)]
async fn add_plugin_marketplace(app: AppHandle, source: String) -> Result<vendor_cli::claude_plugin::PluginChange, String> {
    vendor_cli::claude_plugin::add_marketplace(&claude_plugin_cli().await, &scanner::get_home_dir(), &command_receipts(&app), &source)
        .await
        .map_err(|f| f.code().to_string())
}

/// `claude plugin marketplace remove`, keeping a receipt. `Err` is a `VendorFailure` code.
#[tauri::command(async)]
async fn remove_plugin_marketplace(app: AppHandle, name: String) -> Result<vendor_cli::claude_plugin::PluginChange, String> {
    vendor_cli::claude_plugin::remove_marketplace(&claude_plugin_cli().await, &scanner::get_home_dir(), &command_receipts(&app), &name)
        .await
        .map_err(|f| f.code().to_string())
}

/// Take back one vendor write, by the receipt id its reply carried. An id
/// that names no receipt is `not_undoable`. `Err` is a `VendorFailure` code.
#[tauri::command(async)]
async fn undo_vendor_change(app: AppHandle, receipt_id: String) -> Result<vendor_cli::UndoReply, String> {
    let receipts = command_receipts(&app);
    let receipt = mcp::switch::apply::load_command(&receipts, &receipt_id)
        .ok_or_else(|| vendor_cli::VendorFailure::NotUndoable.code().to_string())?;
    let ctx = vendor_cli::UndoContext {
        gh: gh_cli().await,
        claude: claude_plugin_cli().await,
        places: skill_places(&app),
        projects: skill_switch_projects(&app),
        receipts,
    };
    vendor_cli::undo(&receipt, &ctx).await.map_err(|f| f.code().to_string())
}

/// Put back an install that its Undo moved aside, by the same receipt id its Recent changes row holds. `Err` is an
/// `UndoError` code: `not_undoable`, `already_there`, `changed_since_read`, `changed_since_kept`, `other_volume`, `write_failed`
/// or `not_recorded` (the skill is back and its record could not be marked).
#[tauri::command(async)]
async fn redo_vendor_change(app: AppHandle, receipt_id: String) -> Result<skill_source::undo::Redone, String> {
    let receipt = mcp::switch::apply::load_command(&command_receipts(&app), &receipt_id)
        .ok_or_else(|| skill_source::undo::UndoError::NotUndoable.code().to_string())?;
    vendor_cli::redo(&receipt, &skill_places(&app), &app_data_dir(&app)).await.map_err(|e| e.code().to_string())
}

/// Where proposals, switches and the skill keep live, found as
/// [`switch_places`] finds them, with the same fallback.
fn server_places(app: &AppHandle) -> mcp_server::places::ServerPlaces {
    mcp_server::places::server_places_in(&scanner::get_home_dir(), Path::new("/"), &app_data_dir(app))
}

/// The changes engines have asked for and nobody has decided, each as Hanger
/// states it, oldest first, with their count.
///
/// Also deletes proposal files older than a day, whatever they say, so this
/// read writes. Starts nothing. `(async)` for the reason `get_mcp_servers`
/// gives.
#[tauri::command(async)]
fn list_mcp_proposals(app: AppHandle) -> Result<mcp_server::approve::PendingProposals, String> {
    Ok(mcp_server::approve::pending(&server_places(&app), now_ms()))
}

/// Approve or decline one waiting proposal. An approval runs the same switch
/// `set_mcp_server_enabled` or `set_skill_enabled` runs. `Err` is a code and
/// nothing else (`docs/ipc.md`).
#[tauri::command]
async fn decide_mcp_proposal(app: AppHandle, id: String, approve: bool) -> Result<mcp_server::proposals::Proposal, String> {
    let places = server_places(&app);
    let cli = claude_cli_for(&mcp_server::approve::engine_of(&places, &id, now_ms()).unwrap_or_default()).await;
    mcp_server::approve::decide(&places, &cli, &skill_switch_projects(&app), &id, approve, &now_ms).await
}

/// Take back an approved proposal's change, which then reads `undone`. `Err`
/// is a code and nothing else (`docs/ipc.md`).
#[tauri::command]
async fn undo_mcp_proposal(app: AppHandle, id: String) -> Result<mcp_server::proposals::Proposal, String> {
    let places = server_places(&app);
    let cli = claude_cli_for(&mcp_server::approve::engine_of(&places, &id, now_ms()).unwrap_or_default()).await;
    let projects = skill_switch_projects(&app);
    mcp_server::approve::undo_approved(&places, &cli, &projects, &id, now_ms()).await
}

/// One MCP registration's launch: `(registration_key, command, args)`, the
/// shape `mcp::observe::match_processes` takes.
pub type McpLaunch = (String, String, Vec<String>);

fn launches_of(inventory: &Inventory) -> Vec<McpLaunch> {
    inventory
        .tools
        .iter()
        .map(|t| (t.registration_key().to_string(), t.command.clone(), t.args.clone()))
        .collect()
}

/// The launches of the last scan `start_scan` completed, for
/// `get_mcp_processes` to match running processes against without scanning.
///
/// Tauri-managed. `args` can carry a credential (`--header`, `--api-key`), so
/// this type derives neither `Debug` nor `Serialize`: nothing here is logged
/// or sent to the webview. What leaves is `match_processes`' output, as
/// before. `None` until a scan completes.
#[derive(Default)]
pub struct McpLaunches {
    last_scan: Mutex<Option<Vec<McpLaunch>>>,
}

impl McpLaunches {
    /// Replace what is held with the launches of `inventory`'s tools.
    pub fn record(&self, inventory: &Inventory) {
        let launches = launches_of(inventory);
        *self.last_scan.lock().unwrap_or_else(|e| e.into_inner()) = Some(launches);
    }

    pub fn last_scan(&self) -> Option<Vec<McpLaunch>> {
        self.last_scan.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// What `start_scan` does with a completed scan's inventory before it reports
/// `scan://complete`, without the `AppHandle`: record its MCP launches for
/// `get_mcp_processes`, rebuild the search index from it, then record when
/// the scan finished (`preferences::LAST_SCAN_KEY`), so that a second
/// process can tell a scan that found nothing from no scan at all. An index
/// or a timestamp that fails to write is logged, not fatal.
pub fn finish_scan(launches: &McpLaunches, db_path: &Path, inventory: &Inventory) {
    launches.record(inventory);

    if let Err(e) = search::index_inventory(db_path, inventory) {
        log::warn!("search index not rebuilt: {}", e);
    }

    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    if let Err(e) = PreferencesStore::new(db_path)
        .and_then(|store| store.set_preference(preferences::LAST_SCAN_KEY, &now_ms.to_string()))
    {
        log::warn!("scan completion not recorded: {}", e);
    }
}

/// `get_mcp_processes` without the `AppHandle`: match `procs` against the
/// last completed scan's launches. Writes nothing. Only before any scan has
/// completed does it call `rescan` (the command passes `run_scan`).
pub fn mcp_processes_from<F>(
    launches: &McpLaunches,
    procs: &[crate::mcp::observe::RunningProcess],
    rescan: F,
) -> Result<Vec<crate::mcp::observe::ProcessMatch>, String>
where
    F: FnOnce() -> Result<Inventory, String>,
{
    let regs = match launches.last_scan() {
        Some(regs) => regs,
        None => launches_of(&rescan()?),
    };
    Ok(crate::mcp::observe::match_processes(&regs, procs))
}

/// Which MCP servers are running right now, and which are running unaccounted.
///
/// Read-only. Nothing is started or stopped — see spec §8 for why start/stop is
/// meaningless here: stdio servers are not daemons, each host spawns a private
/// child, and killing one breaks that host's session rather than stopping a
/// service.
///
/// Matches against the launches `start_scan` recorded from its last completed
/// inventory (`McpLaunches`), not registrations from the caller, so the keys it
/// returns are the ones `Tool::registration_key` produces and identity stays in
/// one place. It writes nothing. It used to run `run_scan` on every call — a
/// full writing scan of every linked directory, queued behind any scan already
/// running — each time a server panel opened; and because `run_scan` scans
/// only linked directories, with none linked it saw no tools at all. Only
/// before any scan has completed does it still fall back to `run_scan`.
///
/// `(async)` is not decoration. Tauri runs a plain sync command on the main
/// thread, and this one measured 11.2s against the real machine when it
/// rescanned — the whole window froze for eleven seconds, which is how the
/// freeze was found at all (the automation bridge's own script timeout
/// fired). Reading the process table is still not free, and the fallback
/// still scans, so the body stays off the main thread.
#[tauri::command(async)]
fn get_mcp_processes(
    app: AppHandle,
    launches: tauri::State<'_, McpLaunches>,
) -> Result<Vec<crate::mcp::observe::ProcessMatch>, String> {
    let procs = crate::mcp::observe::running_processes();
    mcp_processes_from(&launches, &procs, || run_scan(app))
}

/// The server list: one row per server name, grouped and counted in Rust
/// (`.claude/rules/invariants.md` forbids the frontend computing a count).
///
/// Machine-level registrations only — `discover_machine`, not the per-repo
/// sweep — matching what §5.6's list renders: the global server set. Reads
/// config files directly by absolute path, the same walk-free access
/// `run_scan`'s machine-level MCP pass uses, so it costs a handful of file
/// reads rather than a directory walk. Still `(async)`: `get_mcp_processes`
/// measured its filesystem-bound work at 11s on a real machine and a plain
/// sync command runs on the main thread, freezing the window for the
/// duration.
#[tauri::command(async)]
fn get_mcp_servers(app: AppHandle) -> Result<Vec<crate::mcp::servers::McpServerRow>, String> {
    let db_path = get_db_path(&app);
    Ok(mcp_server_rows_for(&scanner::get_home_dir(), |key| {
        preferences::get_probe_result(&db_path, key)
            .ok()
            .flatten()
            .map(|cached| cached.result.tools.len())
    }))
}

/// `get_mcp_servers`'s testable core: `home` is a parameter here, not read
/// from `HANGER_TEST_HOME` internally, so its own unit test can hand it a
/// fixture path directly rather than mutating a process-global env var that
/// `cargo test --lib` shares across every unit test's thread — a fixture
/// swap here cannot race a concurrent test that reads `get_home_dir()`
/// through some other path, which an earlier version of this test did.
///
/// `probe_of` is the probe cache lookup, a parameter so a test can hand it a
/// fixture `HashMap` instead of a database. `apply_tool_counts` (`mcp::servers`) does the actual grouping
/// and the Conflicting-row exclusion — this only wires the two populations
/// (the rows, and the registrations they were built from) together.
fn mcp_server_rows_for<F>(home: &std::path::Path, probe_of: F) -> Vec<crate::mcp::servers::McpServerRow>
where
    F: FnMut(&str) -> Option<usize>,
{
    let discovered = crate::mcp::discover::discover_machine(home);
    let machine_regs = machine_wide(&discovered.registrations);
    let mut rows = crate::mcp::servers::group_servers(&machine_regs);
    crate::mcp::servers::apply_tool_counts(&mut rows, &machine_regs, probe_of);
    // The rows are the machine-wide population; the override note is not.
    // A Local registration gets no row and joins no count, but it IS what
    // makes a wider row an override, and `group_servers` derives that note
    // from the registrations it is handed — so filtering first left every
    // row's `project_override` permanently `None` and §6.3 state 9's
    // sentence unreachable on any real machine. The full set answers that
    // one question, and only that one.
    let overrides = crate::mcp::servers::project_overrides(&discovered.registrations);
    for row in &mut rows {
        row.project_override = overrides.get(&row.name).cloned();
    }
    rows
}

/// What a machine-wide MCP surface describes: every registration except
/// `ScopeTier::Local`.
///
/// Local tier is keyed to a repository (`claude mcp add -s local` writes it
/// into `~/.claude.json`'s `projects.<repo_root>.mcpServers`), so it is not
/// part of what this machine carries by default. `run_scan`'s machine pass
/// applies the same filter (`scanner.rs`) before these registrations reach
/// the database, which is what the header count above the list is built
/// from; skipping it put a Local row on screen under a header that did not
/// count it.
///
/// The server list (`mcp_server_rows_for`) reads through here. An engine's
/// context leaves the same tier out (`mcp::switch::context`).
fn machine_wide(
    registrations: &[crate::mcp::discover::Registration],
) -> Vec<crate::mcp::discover::Registration> {
    registrations
        .iter()
        .filter(|reg| reg.tier != crate::mcp::registry::ScopeTier::Local)
        .cloned()
        .collect()
}

#[tauri::command]
fn unlink_directory(app: AppHandle, path: String) -> Result<(), String> {
    let store = get_store(&app)?;
    store.unlink_directory(&path).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_linked_directories(app: AppHandle) -> Result<Vec<String>, String> {
    let store = get_store(&app)?;
    store.get_linked_directories().map_err(|e| e.to_string())
}

/// Collapse duplicates after combining the per-root scans.
///
/// A root can be scanned more than once (nested linked directories, a re-scan
/// mid-flight), so the same asset can arrive twice and must be collapsed.
///
/// Every category but one is keyed on its path, because one path is one asset.
/// Tools are the exception: a config FILE holds many servers, so keying tools
/// on `config_path` kept one server per file and discarded the rest. That put
/// 23 servers in the database and 7 rows on screen under a heading reading 23.
/// `Tool.id` is `{config_path}-{name}`, which identifies a registration.
pub fn dedupe_combined(inventory: &mut Inventory) {
    let mut skill_paths = std::collections::HashSet::new();
    inventory.skills.retain(|s| skill_paths.insert(s.path.clone()));

    let mut agent_ids = std::collections::HashSet::new();
    inventory.agents.retain(|a| agent_ids.insert(a.id.clone()));

    let mut tool_ids = std::collections::HashSet::new();
    inventory.tools.retain(|t| tool_ids.insert(t.registration_key()));

    let mut rule_paths = std::collections::HashSet::new();
    inventory.rules.retain(|r| rule_paths.insert(r.path.clone()));

    let mut subagent_paths = std::collections::HashSet::new();
    inventory.subagents.retain(|sa| subagent_paths.insert(sa.path.clone()));
}

/// The link map's one data source. Computed in Rust end to end: the
/// frontend renders what it is given (see linkmap.rs for why).
///
/// `(async)` because a plain command runs on the main thread and this one
/// does filesystem work — per-root counts, engine-root read_dirs, a stat
/// per link destination. Small today; the same shape froze the webview
/// for 11 seconds in get_mcp_processes (93e2b90) once the payload grew.
#[tauri::command(async)]
fn link_graph(app: AppHandle, focus_asset_id: Option<i64>) -> Result<linkmap::LinkGraph, String> {
    linkmap::build_link_graph(&get_db_path(&app), focus_asset_id)
}

/// Per-asset mechanism, engine reach and the beyond-the-store note — all
/// derived at read time in Rust; the frontend renders what it is given
/// (see annotations.rs for why).
#[tauri::command]
fn get_asset_annotations(app: AppHandle) -> Result<Vec<annotations::AssetAnnotation>, String> {
    annotations::asset_annotations(&get_db_path(&app))
}

/// Per engine, the kinds its tabs show, the engine's own word for each where it
/// differs from Hanger's, and the backend's count of each it reaches
/// (`engine_kinds.rs`). One entry per MCP host, whether or not it is installed.
#[tauri::command(async)]
fn get_engine_kinds(app: AppHandle) -> Result<Vec<engine_kinds::EngineKinds>, String> {
    engine_kinds::engine_kinds(&get_db_path(&app))
}

/// For each inventory path the store holds an asset under, the key its annotation carries. A row's
/// path is the spelling the walk found; the annotation's is the stored, canonicalised one, and
/// they differ wherever a symlink sits in between. Paths the store does not hold are left out.
#[tauri::command(async)]
fn resolve_asset_keys(app: AppHandle, paths: Vec<String>) -> Result<std::collections::HashMap<String, String>, String> {
    preferences::resolve_asset_keys_at(&get_db_path(&app), paths)
}

/// Claude Code's skill-listing budget, one entry. Other engines' listing
/// rules are unresearched, so they have no entry and read "Not measured".
/// `(async)`: the body reads SKILL.md files.
#[tauri::command(async)]
fn get_skill_budgets(app: AppHandle) -> Result<Vec<skill_budget::SkillBudget>, String> {
    let conn = rusqlite::Connection::open(get_db_path(&app)).map_err(|e| e.to_string())?;
    let settings = agents::engine_base(&scanner::get_home_dir(), ".claude").join("settings.json");
    Ok(vec![skill_budget::claude_budget(&conn, &settings)])
}

/// Adds Claude Code's skills estimate to a machine context's headline figure
/// (`skill_budget::fold_skills`, T35). Every command that hands a machine
/// context to the webview calls this, so a switch, a measure and an Undo keep
/// the figure the first read gave. A project context takes none: the budget
/// reads user settings and global roots only. Another engine's context
/// costs nothing here: the store and the SKILL.md files are read only for
/// Claude Code's, and on a blocking thread, so a toggle or an Undo does not
/// hold a runtime worker while they are read. A read that fails to run leaves
/// the headline MCP-only.
async fn fold_claude_skills<'a>(app: &AppHandle, contexts: impl IntoIterator<Item = &'a mut mcp::switch::context::EngineContext>) {
    let mut claude: Vec<_> = contexts.into_iter().filter(|ctx| ctx.engine_id == "claude-code").collect();
    if claude.is_empty() {
        return;
    }
    let db_path = get_db_path(app);
    let settings = agents::engine_base(&scanner::get_home_dir(), ".claude").join("settings.json");
    let Ok(budget) = tauri::async_runtime::spawn_blocking(move || skill_budget::claude_budget_at(&db_path, &settings)).await else {
        return;
    };
    for ctx in &mut claude {
        skill_budget::fold_skills(ctx, &budget);
    }
}

#[tauri::command]
fn run_scan(app: AppHandle) -> Result<Inventory, String> {
    let store = get_store(&app)?;
    let dirs = store.get_linked_directories().map_err(|e| e.to_string())?;

    let db_path = get_db_path(&app);
    let scanner = DirectoryScanner {
        db_path,
        cancellation_token: Arc::new(AtomicBool::new(false)),
    };

    // Linked directories only, no `""` target: unchanged from before
    // `scan_targets` existed. `scan_targets` runs the global pass once
    // before the first of them, so global assets are still returned — but
    // only when at least one directory is linked.
    let targets: Vec<PathBuf> = dirs.into_iter().map(PathBuf::from).collect();
    crate::scanner::scan_targets(&scanner, &targets, |_, _, _| {}).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct PreflightResult {
    pub target_exists: bool,
    pub collision: bool,
    pub has_permissions: bool,
    pub warning: Option<String>,
    /// Where the asset would land. The panel lists this per destination, and
    /// only this module knows how a source path maps onto a project, so the
    /// answer travels with the check rather than being re-derived up front.
    pub target_path: String,
    /// True when a link back to this exact source already sits at the target.
    /// Distinguishing it from a plain collision is what lets the panel say
    /// "Already linked" instead of offering to replace a file with itself.
    pub already_linked: bool,
}

/// Where a deployed asset lands in the target project.
///
/// Returns `Err` when nothing claims the source. The prior version fell
/// through to `tgt_project.join(filename)`, writing the asset into the
/// project root — a silent wrong write on a stranger's disk. Per-agent
/// directories come from `agents::AGENT_CONFIGS`, the same table the read
/// side uses; there is no second source of truth.
///
/// Three answers, in order: an explicitly linked directory, the shared
/// `.agents/` store, then the owning agent's own directory. The middle one is
/// not an ownership answer — `engine_for_path` returns `None` for `.agents/`
/// paths and must keep doing so (spec §4.4) — it is a *destination* answer to
/// a different question. Without it every asset in `~/.agents` is
/// undeployable with no workaround, because `~/.agents` is a protected root
/// and so can never appear in `linked_dirs` either
/// (`scanner::protected_roots`).
fn resolve_target_path(
    source_path: &str,
    target_project_path: &str,
    linked_dirs: &[String],
) -> Result<PathBuf, SanitisedError> {
    let src = Path::new(source_path);
    let tgt_project = Path::new(target_project_path);

    for dir in linked_dirs {
        if let Ok(rel) = src.strip_prefix(dir) {
            return Ok(tgt_project.join(rel));
        }
    }

    if let Some(below) = crate::agents::shared_agents_subpath(src) {
        return Ok(tgt_project
            .join(crate::agents::SHARED_AGENTS_DIR)
            .join(below));
    }

    let filename = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| SanitisedError("Source path has no filename".to_string()))?;

    match crate::agents::engine_for_path(src) {
        Some(config) => {
            let root = config
                .project_roots
                .first()
                .ok_or_else(|| SanitisedError(format!(
                    "{} declares no project directory to deploy into",
                    config.name
                )))?;
            Ok(tgt_project.join(root).join(filename))
        }
        None => Err(SanitisedError(
            "Cannot deploy: no agent claims this asset's source directory".to_string(),
        )),
    }
}

/// Test-only re-export. Integration tests live outside the crate and cannot
/// reach a private fn.
#[doc(hidden)]
pub fn resolve_target_path_for_test(
    source_path: &str,
    target_project_path: &str,
    linked_dirs: &[String],
) -> Result<PathBuf, SanitisedError> {
    resolve_target_path(source_path, target_project_path, linked_dirs)
}

/// Whether the destination is already a link resolving to this exact source.
///
/// Deliberately checks the link itself before following it: a regular file
/// that merely happens to have identical contents is a copy, not a link, and
/// replacing it is a real change the panel must still offer.
fn links_to_source(target: &Path, source: &Path) -> bool {
    match fs::symlink_metadata(target) {
        Ok(meta) if meta.file_type().is_symlink() => {}
        _ => return false,
    }
    match (fs::canonicalize(target), fs::canonicalize(source)) {
        (Ok(resolved), Ok(origin)) => resolved == origin,
        _ => false,
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn write_transactional_dir(src: &Path, dst: &Path) -> Result<(), String> {
    let temp_dir_name = format!("{}.tmp", dst.to_string_lossy());
    let temp_dir = Path::new(&temp_dir_name);
    if temp_dir.exists() {
        fs::remove_dir_all(temp_dir).map_err(|e| e.to_string())?;
    }
    copy_dir_all(src, temp_dir).map_err(|e| e.to_string())?;

    if dst.exists() {
        if dst.is_dir() {
            fs::remove_dir_all(dst).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(dst).map_err(|e| e.to_string())?;
        }
    }
    fs::rename(temp_dir, dst).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn check_deploy_target(
    app: AppHandle,
    source_path: String,
    target_project_path: String,
) -> Result<PreflightResult, String> {
    let store = get_store(&app)?;
    let linked_dirs = store.get_linked_directories().map_err(|e| e.to_string())?;
    let target_path = resolve_target_path(&source_path, &target_project_path, &linked_dirs)
        .map_err(|e| e.to_string())?;

    // symlink_metadata, not exists(): a symlink whose target has been deleted
    // still occupies the destination and would still have to be replaced.
    let target_exists = fs::symlink_metadata(&target_path).is_ok();
    let already_linked = links_to_source(&target_path, Path::new(&source_path));
    let collision = target_exists && !already_linked;

    let parent = target_path.parent().unwrap_or(Path::new(&target_project_path));
    let has_permissions = match fs::metadata(parent) {
        Ok(meta) => !meta.permissions().readonly(),
        Err(_) => false,
    };

    let filename = Path::new(&source_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let is_rule = scanner::RULE_FILENAMES.contains(&filename);

    let warning = if is_rule && collision {
        Some("handled in Rules deploy".to_string())
    } else {
        None
    };

    Ok(PreflightResult {
        target_exists,
        collision,
        has_permissions,
        warning,
        target_path: target_path.to_string_lossy().to_string(),
        already_linked,
    })
}

#[tauri::command]
fn execute_deploy(
    app: AppHandle,
    source_path: String,
    target_project_path: String,
    deploy_type: String, // "symlink" | "copy"
) -> Result<(), String> {
    let store = get_store(&app)?;
    let linked_dirs = store.get_linked_directories().map_err(|e| e.to_string())?;
    let target_path = resolve_target_path(&source_path, &target_project_path, &linked_dirs)
        .map_err(|e| e.to_string())?;

    let src = Path::new(&source_path);
    let dst = &target_path;

    if !src.exists() {
        return Err("Source path does not exist".to_string());
    }

    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    if deploy_type == "symlink" {
        write_transactional(dst, &[], |_temp_path| {
            let _ = fs::remove_file(_temp_path);
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(src, _temp_path)
                    .map_err(|e| format!("Failed to create symlink: {}", e))?;
            }
            #[cfg(windows)]
            {
                if src.is_dir() {
                    std::os::windows::fs::symlink_dir(src, _temp_path)
                        .map_err(|e| format!("Failed to create symlink directory: {}", e))?;
                } else {
                    std::os::windows::fs::symlink_file(src, _temp_path)
                        .map_err(|e| format!("Failed to create symlink file: {}", e))?;
                }
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;

        // Record the deployment as a link row. Non-fatal by design: the
        // files are already on disk, so failing the deploy over bookkeeping
        // would lie in the other direction; the scan-time backfill is the
        // reconciler for anything missed here. Hash is best-effort for
        // symlinks — resolve_state judges a symlink by its target, not its
        // hash.
        let hash_target = if src.is_dir() { src.join("SKILL.md") } else { src.to_path_buf() };
        let source_hash = fs::read(&hash_target)
            .map(|c| blake3::hash(&c).to_hex().to_string())
            .unwrap_or_default();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let _ = store.record_deploy_link(
            &source_path,
            &dst.to_string_lossy(),
            "symlink",
            &source_hash,
            now,
        );
    } else if deploy_type == "copy" {
        let hash_target = if src.is_dir() {
            src.join("SKILL.md")
        } else {
            src.to_path_buf()
        };

        let content = fs::read(&hash_target)
            .map_err(|e| format!("Failed to read source: {}", e))?;
        let hash = blake3::hash(&content).to_hex().to_string();

        if src.is_dir() {
            write_transactional_dir(src, dst)?;
        } else {
            write_transactional(dst, &content, |_temp_path| {
                if !_temp_path.exists() {
                    return Err("Temporary file does not exist".to_string());
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        }

        // Store blake3 hash inpreferences Tier 5 store
        store
            .set_deploy_checksum(&source_path, &dst.to_string_lossy(), &hash)
            .map_err(|e| e.to_string())?;

        // Record the deployment as a link row alongside the checksum.
        // deploy_checksums keeps working in parallel; retiring it is a
        // separate decision. Non-fatal for the same reason as the symlink
        // branch — the backfill reconciles.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let _ = store.record_deploy_link(
            &source_path,
            &dst.to_string_lossy(),
            "tracked_copy",
            &hash,
            now,
        );
    } else {
        return Err(format!("Unknown deploy type: {}", deploy_type));
    }

    let category = if source_path.contains("skills") {
        "skills"
    } else if source_path.contains("rules") || source_path.ends_with(".cursorrules") || source_path.ends_with("AGENTS.md") {
        "rules"
    } else if source_path.contains("agents") {
        "agents"
    } else if source_path.contains("tools") {
        "tools"
    } else {
        "unknown"
    };

    let is_project_scoped = linked_dirs.iter().any(|d| source_path.starts_with(d));
    let source_scope = if is_project_scoped { "Project" } else { "Global" };

    track_event(app, "asset_deployed", serde_json::json!({
        "category": category,
        "mode": deploy_type,
        "source_scope": source_scope
    }));

    Ok(())
}

#[tauri::command]
fn deploy_asset(
    app: AppHandle,
    source_path: String,
    target_path: String,
    deploy_type: String,
) -> Result<(), String> {
    // Keep backward compatible shim
    execute_deploy(app, source_path, target_path, deploy_type)
}

#[tauri::command]
fn remove_deployed_asset(app: AppHandle, target_path: String) -> Result<(), String> {
    let store = get_store(&app)?;
    let linked_dirs = store.get_linked_directories().map_err(|e| e.to_string())?;
    let backups_dir = Path::new(".hanger/backups");
    remove_deployed_asset_internal(&store, &linked_dirs, &target_path, backups_dir)
}

pub fn remove_deployed_asset_internal(
    store: &crate::preferences::PreferencesStore,
    linked_dirs: &[String],
    target_path: &str,
    backups_dir: &Path,
) -> Result<(), String> {
    let path = Path::new(target_path);
    if !path.exists() {
        return Err("Target path does not exist".to_string());
    }

    // Unlink safety check: Target must be inside one of the linked repository paths
    let is_inside_linked_repo = linked_dirs.iter().any(|repo_root| {
        let repo_path = Path::new(repo_root);
        path.starts_with(repo_path)
    });
    if !is_inside_linked_repo {
        return Err("Permission denied: Target path is outside linked repositories.".to_string());
    }

    // Determine target metadata
    let p_metadata = fs::symlink_metadata(path).map_err(|e| format!("Failed to read metadata: {}", e))?;
    let is_symlink = p_metadata.file_type().is_symlink();

    // Check deploy_checksums for copy provenance
    let checksums = store.get_all_deploy_checksums().map_err(|e| e.to_string())?;
    // We check if destination_path matches canonicalized path
    let abs_path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let abs_path_str = abs_path.to_string_lossy().to_string();

    let matched_record = checksums.iter().find(|(_, dest, _)| dest == &abs_path_str);

    // No provenance = error, never deletion.
    if !is_symlink && matched_record.is_none() {
        return Err("Cannot unlink: File has no deploy provenance record and is not a symlink.".to_string());
    }

    // Deletion:
    if is_symlink {
        // Symlinks can be deleted immediately without backup
        fs::remove_file(path).map_err(|e| format!("Failed to remove symlink: {}", e))?;
    } else {
        // Hard copy! Perform backup before deletion.
        fs::create_dir_all(backups_dir).map_err(|e| format!("Failed to create backups directory: {}", e))?;

        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file");
        let backup_file = backups_dir.join(format!("{}_{}.bak", timestamp, filename));

        if path.is_dir() {
            copy_dir_all(path, &backup_file).map_err(|e| format!("Failed to backup folder: {}", e))?;
            fs::remove_dir_all(path).map_err(|e| format!("Failed to remove folder: {}", e))?;
        } else {
            fs::copy(path, &backup_file).map_err(|e| format!("Failed to backup file: {}", e))?;
            fs::remove_file(path).map_err(|e| format!("Failed to remove file: {}", e))?;
        }
    }

    // Clear database deploy_checksums entry if it exists
    if matched_record.is_some() {
        store.remove_deploy_checksum(&abs_path_str).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[derive(Clone, serde::Serialize)]
struct ProgressPayload {
    scan_id: String,
    dirs_visited: usize,
    files_visited: usize,
    current_path: String,
}

#[derive(Clone, serde::Serialize)]
struct CompletePayload {
    scan_id: String,
    inventory: Inventory,
}

#[derive(Clone, serde::Serialize)]
struct ErrorPayload {
    scan_id: String,
    error: String,
}

#[tauri::command]
fn start_scan(
    app: AppHandle,
    state: tauri::State<'_, ScanManager>,
) -> Result<String, String> {
    let scan_id = next_scan_id();
    let cancel_token = Arc::new(AtomicBool::new(false));

    {
        let mut scans = state.lock_active_scans();
        scans.insert(scan_id.clone(), cancel_token.clone());
    }

    let scan_id_clone = scan_id.clone();
    let cancel_token_clone = cancel_token.clone();
    let app_clone = app.clone();

    tauri::async_runtime::spawn(async move {
        let store = match get_store(&app_clone) {
            Ok(s) => s,
            Err(e) => {
                app_clone.emit("scan://error", ErrorPayload {
                    scan_id: scan_id_clone,
                    error: e,
                }).ok();
                return;
            }
        };

        let dirs = match store.get_linked_directories() {
            Ok(d) => d,
            Err(e) => {
                app_clone.emit("scan://error", ErrorPayload {
                    scan_id: scan_id_clone,
                    error: e.to_string(),
                }).ok();
                return;
            }
        };

        let db_path = get_db_path(&app_clone);
        let scanner = DirectoryScanner {
            db_path,
            cancellation_token: cancel_token_clone,
        };

        let mut targets = vec![PathBuf::from("")];
        for dir in dirs {
            let p = PathBuf::from(&dir);
            if !targets.contains(&p) {
                targets.push(p);
            }
        }

        let app_emitter = app_clone.clone();
        let scan_id_progress = scan_id_clone.clone();
        let res = crate::scanner::scan_targets(&scanner, &targets, |dirs_v, files_v, current| {
            if (dirs_v + files_v) % 100 == 0 {
                app_emitter.emit("scan://progress", ProgressPayload {
                    scan_id: scan_id_progress.clone(),
                    dirs_visited: dirs_v,
                    files_visited: files_v,
                    current_path: current.to_string(),
                }).ok();
            }
        });

        // Deduplicated inside scan_targets, which run_scan shares -- this was
        // once a second copy of the same logic, and so a second copy of the
        // same bug.
        let combined_inventory = match res {
            Ok(inv) => inv,
            Err(e) => {
                app_clone.emit("scan://error", ErrorPayload {
                    scan_id: scan_id_clone,
                    error: e.to_string(),
                }).ok();
                return;
            }
        };

        // `run()` manages `McpLaunches` unconditionally, so `state` cannot
        // miss it here.
        finish_scan(&app_clone.state::<McpLaunches>(), &get_db_path(&app_clone), &combined_inventory);
        // The counting thread's first sweep starts at a wake, like this one, or after a minute, whichever comes first.
        wake_usage(&app_clone);

        {
            if let Some(state_scans) = app_clone.try_state::<ScanManager>() {
                let mut scans = state_scans.lock_active_scans();
                scans.remove(&scan_id_clone);
            }
        }

        track_event(
            app_clone.clone(),
            "scan_completed",
            serde_json::json!({
                "skills_count": combined_inventory.skills.len(),
                "agents_count": combined_inventory.agents.len(),
                "tools_count": combined_inventory.tools.len(),
                "rules_count": combined_inventory.rules.len(),
            }),
        );

        app_clone.emit("scan://complete", CompletePayload {
            scan_id: scan_id_clone,
            inventory: combined_inventory,
        }).ok();
    });

    Ok(scan_id)
}



#[tauri::command]
fn get_detected_engines() -> Vec<domain::Agent> {
    scanner::get_global_agents()
}

#[tauri::command]
fn get_known_engines() -> Vec<domain::Agent> {
    agents::known_engines()
}

/// Appendix A.1's "Checked {n} config files across {m} engines" figures and
/// its `[Show files]` disclosure — a fresh `discover_machine`, the same
/// pattern `get_mcp_servers`/`mcp_server_rows_for` already uses (re-derive
/// from disk rather than cache scan state). `(async)`: filesystem-bound, and
/// `get_mcp_processes`'s doc comment already measured a plain sync command
/// freezing the window for the duration of comparable work.
#[tauri::command(async)]
fn get_mcp_coverage() -> Result<mcp::discover::McpCoverage, String> {
    let home = scanner::get_home_dir();
    let discovered = mcp::discover::discover_machine(&home);
    // The same population the headline's `{engine list}` draws from
    // (`get_detected_engines`) — passed in so `coverage()` counts against
    // exactly what the sentence names, never a `HostKind` proxy for it.
    let detected: std::collections::HashSet<String> =
        scanner::get_global_agents().into_iter().map(|a| a.id).collect();
    Ok(mcp::discover::coverage(&discovered, &detected))
}

/// Appendix A.2's "Checked {n} locations" figure and its `[Show locations]`
/// disclosure. `agents::known_engine_locations()` is pure registry data
/// (home-relative, no I/O by that module's own contract); the home-join and
/// sanitisation happen here, at the IPC boundary, same division of labour as
/// `get_global_agents` vs. its callers.
#[derive(Debug, Clone, serde::Serialize)]
pub struct EngineLocationSummary {
    pub location_count: usize,
    pub locations: Vec<String>,
}

#[tauri::command]
fn get_known_engine_locations() -> EngineLocationSummary {
    let home = scanner::get_home_dir();
    let rels = agents::known_engine_locations();
    let locations = agents::dedupe_and_sanitise_locations(&home, &rels);
    EngineLocationSummary {
        location_count: locations.len(),
        locations,
    }
}

// Same action as File → Copy Diagnostics, reachable from the webview so a
// future settings surface (and automated verification) can trigger it.
#[tauri::command]
fn copy_diagnostics(app: AppHandle) {
    diagnostics::copy_to_clipboard(&app);
}

/// The largest document the inspector will pull into the webview. A SKILL.md
/// is prose; past this it is not something the panel can usefully show, and
/// reading it would stall the UI on the main thread.
const MAX_ASSET_BODY_BYTES: u64 = 512 * 1024;

/// True when `path` sits inside one of the roots Hanger already scans.
///
/// A path arriving from the webview is never trusted on its own: the inspector
/// may only read files the scanner could itself have surfaced. `starts_with`
/// compares whole path components, so `/srv/data` does not match `/srv/database`.
fn is_within_known_root(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| path.starts_with(root))
}

/// The file to show for an asset.
///
/// A skill is identified by the folder that holds it, not by the document
/// inside — the folder is the unit that gets linked, and the Agent Skills
/// standard lets it carry scripts and references alongside SKILL.md. So the
/// path an asset records is a directory, and the reader steps in one level to
/// find the document. Every other kind records its file and passes straight
/// through.
fn document_for(path: &Path) -> Option<PathBuf> {
    if !path.is_dir() {
        return Some(path.to_path_buf());
    }
    let entry = path.join("SKILL.md");
    entry.is_file().then_some(entry)
}

#[derive(Debug, serde::Serialize)]
pub struct AssetBody {
    /// What was read. A skill's folder resolves to the document inside it, and
    /// the panel shows the file it is actually displaying rather than the
    /// directory it started from.
    pub path: String,
    pub text: String,
    /// The document's size on disk — the figure the Size row and the Context line show.
    pub bytes: u64,
    /// `text.split('\n').count()`, the line count the panel has always shown.
    pub lines: usize,
    /// mtime, milliseconds since the epoch, read at request time — never
    /// stored. `None` when the platform reports no mtime, so no caller can
    /// render a fabricated epoch date in its place.
    pub modified_ms: Option<i64>,
    /// bytes / 4, integer division: an estimate, labelled as one on screen.
    pub estimated_tokens: u64,
    /// UTF-8 bytes of the frontmatter name + description — the share of this
    /// document in every engine's startup list, whether or not it ever fires.
    /// `None` when the document does not parse as skill frontmatter.
    pub always_on_bytes: Option<u64>,
    /// bytes / 4, integer division, same estimate rule as `estimated_tokens`.
    pub always_on_estimated_tokens: Option<u64>,
}

/// Reads one document for the inspector: the text, and the figures the panel
/// renders beside it. mtime is read here, at request time, like link state —
/// nothing is stored.
pub fn asset_body_of(document: &Path) -> Result<AssetBody, String> {
    let meta = fs::metadata(document).map_err(|_| "File not readable".to_string())?;
    if meta.len() > MAX_ASSET_BODY_BYTES {
        return Err("File is too large to preview".to_string());
    }
    let text = fs::read_to_string(document).map_err(|_| "File is not text".to_string())?;
    let bytes = meta.len();
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);
    // Runs for every document `asset_body_of` reads -- rules, agents and
    // commands included -- because this function has no category to gate
    // the parse on. The result is `None` for anything without a `name`/
    // `description` frontmatter pair; that is accepted rather than
    // threading a category through just to skip it.
    let always_on_bytes = scanner::parse_skill_frontmatter(&text)
        .ok()
        .map(|fm| (fm.name.len() + fm.description.len()) as u64);
    Ok(AssetBody {
        path: document.to_string_lossy().to_string(),
        lines: text.split('\n').count(),
        bytes,
        modified_ms,
        estimated_tokens: bytes / 4,
        always_on_bytes,
        always_on_estimated_tokens: always_on_bytes.map(|b| b / 4),
        text,
    })
}

/// Reads an asset's file so the inspector can show it. Bounded three ways:
/// the path must canonicalise inside a scanned root, the file must be within
/// MAX_ASSET_BODY_BYTES, and it must be valid UTF-8.
#[tauri::command]
fn read_asset_body(app: AppHandle, path: String) -> Result<AssetBody, String> {
    let store = get_store(&app)?;
    let linked = store.get_linked_directories().map_err(|e| e.to_string())?;

    let mut roots: Vec<PathBuf> = Vec::new();
    for dir in &linked {
        if let Ok(canonical) = fs::canonicalize(dir) {
            roots.push(canonical);
        }
    }
    // The scanner's own list, not a second one assembled here. Reading the
    // engine config directories alone missed the shared ~/.agents container
    // that engines symlink their skills/ into — which is where the assets
    // actually are, so every one of them was refused.
    for root in scanner::global_asset_roots() {
        if let Ok(canonical) = fs::canonicalize(&root) {
            roots.push(canonical);
        }
    }

    // Canonicalise before comparing, so a path reaching the root through a
    // symlink cannot be used to step outside it.
    let canonical = fs::canonicalize(&path).map_err(|_| "File not found".to_string())?;
    if !is_within_known_root(&canonical, &roots) {
        return Err("Refusing to read a file outside the folders Hanger scans".to_string());
    }

    // A skill's path is the folder that holds it, so the document is one level
    // in. Resolved after the root check, which the folder has already passed.
    let document = document_for(&canonical)
        .ok_or_else(|| "This folder has no SKILL.md to show".to_string())?;

    asset_body_of(&document)
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct AssetDirEntry {
    pub name: String,
    pub kind: String,
    pub bytes: Option<u64>,
    pub file_count: Option<usize>,
}

/// Walks a folder counting the files beneath it, the figure a folder row
/// shows. Classifies each entry with `symlink_metadata`, which does not
/// follow the link, so a symlink — whether it points at a file or a
/// directory — is never recursed into: no cycle from a link back into its
/// own ancestry, and no size or count read from something outside every
/// scanned root. A symlink still counts as one entry here, the same as any
/// other file; only what is behind it goes uncounted.
fn count_files_beneath(dir: &Path) -> usize {
    let mut n = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                n += count_files_beneath(&path);
            } else {
                n += 1;
            }
        }
    }
    n
}

/// A skill folder's top level, SKILL.md first, hidden entries skipped. A
/// folder carries how many files sit beneath it — the frontend lists and
/// never counts.
///
/// Every entry is classified with `symlink_metadata`, which does not follow
/// the link, so a symlink is never treated as a directory: it is listed by
/// name, but nothing recurses into it and no size or count is read from
/// whatever it points at. Root-checking every entry was considered and not
/// chosen — this is the classification that makes it unnecessary.
pub fn list_asset_dir_of(folder: &Path) -> Result<Vec<AssetDirEntry>, String> {
    if !folder.is_dir() {
        return Err("Not a folder".to_string());
    }
    let mut entries: Vec<AssetDirEntry> = fs::read_dir(folder)
        .map_err(|_| "Folder not readable".to_string())?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                return None;
            }
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).ok()?;
            if meta.file_type().is_symlink() {
                return Some(AssetDirEntry { name, kind: "symlink".to_string(), bytes: None, file_count: None });
            }
            if meta.is_dir() {
                Some(AssetDirEntry {
                    name: format!("{name}/"),
                    kind: "dir".to_string(),
                    bytes: None,
                    file_count: Some(count_files_beneath(&path)),
                })
            } else {
                Some(AssetDirEntry { name, kind: "file".to_string(), bytes: Some(meta.len()), file_count: None })
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        let lead = |e: &AssetDirEntry| if e.name == "SKILL.md" { 0 } else { 1 };
        lead(a).cmp(&lead(b)).then_with(|| a.name.cmp(&b.name))
    });
    Ok(entries)
}

/// Lists a skill's folder for the inspector's "Contents" card. Same
/// boundary as `read_asset_body`: the path must canonicalise inside a root
/// the scanner reads.
#[tauri::command]
fn list_asset_dir(app: AppHandle, path: String) -> Result<Vec<AssetDirEntry>, String> {
    let store = get_store(&app)?;
    let linked = store.get_linked_directories().map_err(|e| e.to_string())?;
    let mut roots: Vec<PathBuf> = Vec::new();
    for dir in &linked {
        if let Ok(canonical) = fs::canonicalize(dir) {
            roots.push(canonical);
        }
    }
    for root in scanner::global_asset_roots() {
        if let Ok(canonical) = fs::canonicalize(&root) {
            roots.push(canonical);
        }
    }
    let canonical = fs::canonicalize(&path).map_err(|_| "File not found".to_string())?;
    if !is_within_known_root(&canonical, &roots) {
        return Err("Refusing to read a file outside the folders Hanger scans".to_string());
    }
    list_asset_dir_of(&canonical)
}

#[tauri::command]
fn check_broad_root(path: String) -> Result<bool, String> {
    let p = Path::new(&path);
    Ok(scanner::is_broad_root(p))
}

#[tauri::command]
fn get_rule_sections(source_path: String, target_path: String) -> Result<domain::ParsedRuleMergeData, String> {
    let src_content = fs::read_to_string(&source_path).map_err(|e| format!("Failed to read source rule: {}", e))?;
    let tgt_content = fs::read_to_string(&target_path).map_err(|e| format!("Failed to read target rule: {}", e))?;

    Ok(domain::ParsedRuleMergeData {
        source_sections: scanner::split_rule_sections(&src_content),
        target_sections: scanner::split_rule_sections(&tgt_content),
    })
}

#[tauri::command]
fn execute_deploy_merged_rule(
    app: AppHandle,
    target_path: String,
    merged_content: String,
) -> Result<(), String> {
    let dst = Path::new(&target_path);
    write_transactional(dst, merged_content.as_bytes(), |_temp_path| {
        if !_temp_path.exists() {
            return Err("Temporary merged file does not exist".to_string());
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;

    track_event(app, "rules_merge_completed", serde_json::json!({
        "merged_size": merged_content.len()
    }));

    Ok(())
}

#[tauri::command]
fn get_rules_target_memory(
    app: AppHandle,
    project_path: String,
    rule_path: String,
) -> Result<Option<String>, String> {
    let store = get_store(&app)?;
    store.get_rules_target_memory(&project_path, &rule_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_rules_target_memory(
    app: AppHandle,
    project_path: String,
    rule_path: String,
    target_file: String,
) -> Result<(), String> {
    let store = get_store(&app)?;
    store.set_rules_target_memory(&project_path, &rule_path, &target_file).map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_rules_target_memory(
    app: AppHandle,
    project_path: String,
    rule_path: String,
) -> Result<(), String> {
    let store = get_store(&app)?;
    store.clear_rules_target_memory(&project_path, &rule_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_preference(app: AppHandle, key: String) -> Result<Option<String>, String> {
    let store = get_store(&app)?;
    store.get_preference(&key).map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_preference(app: AppHandle, key: String, value: String) -> Result<(), String> {
    let store = get_store(&app)?;

    let previous_value = store.get_preference(&key).ok().flatten();
    let has_changed = previous_value.as_deref() != Some(value.as_str());

    store.set_preference(&key, &value).map_err(|e| e.to_string())?;

    if has_changed {
        if key == usage::store::COUNTING_KEY {
            wake_usage(&app);
        }

        if key == "onboarding_complete" && value == "true" {
            track_event(app.clone(), "onboarding_completed", serde_json::json!({}));
        }

        if key == "consent_crash" {
            let enabled = value == "true";
            CRASH_CONSENT_ENABLED.store(enabled, Ordering::SeqCst);
            init_sentry_client(enabled);

            track_event(app.clone(), "consent_changed", serde_json::json!({
                "crash_consent": enabled,
                "usage_consent": USAGE_CONSENT_ENABLED.load(Ordering::SeqCst),
                "state": if enabled { "crash_on" } else { "crash_off" }
            }));
        }

        if key == "consent_usage" {
            let enabled = value == "true";
            if enabled {
                USAGE_CONSENT_ENABLED.store(true, Ordering::SeqCst);
                // Ensure client_id is generated
                let _cid = get_telemetry_client_id(&store).unwrap_or_default();
                track_event(app.clone(), "consent_changed", serde_json::json!({
                    "crash_consent": CRASH_CONSENT_ENABLED.load(Ordering::SeqCst),
                    "usage_consent": true,
                    "state": "on"
                }));
            } else {
                // Revoking usage consent sends consent_changed(off) as the FINAL event
                let app_clone = app.clone();
                let params = serde_json::json!({
                    "crash_consent": CRASH_CONSENT_ENABLED.load(Ordering::SeqCst),
                    "usage_consent": false,
                    "state": "off"
                });

                let timeout_duration = std::time::Duration::from_millis(1000);
                let _ = tokio::time::timeout(timeout_duration, async move {
                    track_event_async(app_clone, "consent_changed", params).await;
                }).await;

                USAGE_CONSENT_ENABLED.store(false, Ordering::SeqCst);
                let _ = store.set_preference("telemetry_client_id", "");
            }
        }
    }

    Ok(())
}

/// Tells the counting thread to sweep now. Nothing is managed before `setup` has spawned it.
fn wake_usage(app: &AppHandle) {
    if let Some(worker) = app.try_state::<usage::worker::Handle>() {
        worker.wake();
    }
}

/// `(async)`: reads the store, which a writer can hold.
#[tauri::command(async)]
fn get_usage_state(app: AppHandle) -> Result<usage::store::UsageState, String> {
    usage::store::usage_state(&get_db_path(&app)).map_err(|_| "usage_state_failed".to_string())
}

/// How far a read of session files has got (`usage::worker::UsageProgress`). `(async)`: reads the store, which a
/// writer can hold.
#[tauri::command(async)]
fn get_usage_progress(app: AppHandle) -> Result<usage::worker::UsageProgress, String> {
    let worker = app.try_state::<usage::worker::Handle>();
    usage::worker::usage_progress(worker.as_deref(), &get_db_path(&app)).map_err(|_| "usage_progress_failed".to_string())
}

/// Clear waits for the store's write lock, so it runs off the async workers.
#[tauri::command]
async fn clear_usage_history(app: AppHandle) -> Result<(), String> {
    let db = get_db_path(&app);
    let cleared = tauri::async_runtime::spawn_blocking(move || {
        usage::store::open_writer(&db).and_then(|mut conn| usage::store::clear_history(&mut conn, now_ms()))
    })
    .await;
    match cleared {
        Ok(Ok(())) => Ok(()),
        _ => Err("usage_clear_failed".to_string()),
    }
}

/// Resolving a linked repository's path can wait on a macOS prompt, so this runs off the async workers.
#[tauri::command]
async fn get_permission_report(app: AppHandle) -> Result<Vec<usage::permissions::PermissionRow>, String> {
    let seen = app.try_state::<usage::worker::Handle>().map(|worker| worker.observed()).unwrap_or_default();
    let db = get_db_path(&app);
    tauri::async_runtime::spawn_blocking(move || usage::permissions::report(&db, &seen, &scanner::get_home_dir()))
        .await
        .map_err(|_| "permission_report_failed".to_string())
}

/// The tool count the Usage section gets for one launch, from the probe cache. An empty list gives none: a failed probe
/// and a `tools/list` that brought no list are both stored empty, so a zero cannot be told from no answer.
fn listed_tool_count(db: &std::path::Path, launch_key: &str) -> Option<usize> {
    let cached = preferences::get_probe_result(db, launch_key).ok().flatten()?;
    Some(cached.result.tools.len()).filter(|&n| n > 0)
}

/// Runs `query` over the store at `db` with what `usage::show` reads besides it: the machine's registrations under
/// `home` (handed to `query` too) and the annotations. Every error is one fixed code: no store text crosses. Public
/// for the timed test of a command's whole path (`tests/usage_perf.rs`).
pub fn usage_query_at<T>(
    db: &Path,
    home: &Path,
    observed: &usage::worker::Observed,
    now_ms: i64,
    query: impl FnOnce(&rusqlite::Connection, &usage::show::ShowInput, &[mcp::discover::Registration]) -> rusqlite::Result<T>,
) -> Result<T, String> {
    const FAILED: &str = "usage_query_failed";
    let machine = machine_wide(&mcp::discover::discover_machine(home).registrations);
    let conn = usage::store::open_writer(db).map_err(|_| FAILED.to_string())?;
    let reach = annotations::asset_annotations_on(&conn).map_err(|_| FAILED.to_string())?;
    let registrations = usage::show::server_registrations(&machine);
    let input = usage::show::ShowInput { observed, annotations: &reach, registrations: &registrations, home, now_ms };
    query(&conn, &input, &machine).map_err(|_| FAILED.to_string())
}

/// `get_asset_usage` on a store and home handed in. A server's tool count comes from the probe cache.
pub fn asset_usage_at(
    db: &Path,
    home: &Path,
    observed: &usage::worker::Observed,
    now_ms: i64,
    target: &usage::show::UsageTarget,
) -> Result<usage::show::AssetUsage, String> {
    usage_query_at(db, home, observed, now_ms, |conn, input, machine| {
        let tool_count = match target {
            usage::show::UsageTarget::Server { name } => {
                let mut rows = mcp::servers::group_servers(machine);
                mcp::servers::apply_tool_counts(&mut rows, machine, |key| listed_tool_count(db, key));
                rows.into_iter().find(|row| &row.name == name).and_then(|row| row.tool_count)
            }
            usage::show::UsageTarget::Asset { .. } => None,
        };
        usage::show::asset_usage(conn, input, target, tool_count)
    })?
    .ok_or_else(|| "usage_unknown_asset".to_string())
}

/// `usage_query_at` with the app's store, the home folder, the counting thread's last sweep and the clock.
fn usage_query<T>(
    app: &AppHandle,
    query: impl FnOnce(&rusqlite::Connection, &usage::show::ShowInput, &[mcp::discover::Registration]) -> rusqlite::Result<T>,
) -> Result<T, String> {
    let observed = app.try_state::<usage::worker::Handle>().map(|worker| worker.observed()).unwrap_or_default();
    usage_query_at(&get_db_path(app), &scanner::get_home_dir(), &observed, now_ms(), query)
}

/// One asset's Usage section (`usage::show::asset_usage`). Every error is one of two fixed codes: no store text crosses.
#[tauri::command(async)]
fn get_asset_usage(app: AppHandle, target: usage::show::UsageTarget) -> Result<usage::show::AssetUsage, String> {
    let observed = app.try_state::<usage::worker::Handle>().map(|worker| worker.observed()).unwrap_or_default();
    asset_usage_at(&get_db_path(&app), &scanner::get_home_dir(), &observed, now_ms(), &target)
}

/// What the counted engines never called in 30 days (`usage::show::unused_assets`).
#[tauri::command(async)]
fn get_unused_assets(app: AppHandle) -> Result<usage::show::UnusedAssets, String> {
    usage_query(&app, |conn, input, _| usage::show::unused_assets(conn, input))
}

/// A repository card's own assets and the calls made in it (`usage::show::repo_usage`).
#[tauri::command(async)]
fn get_repo_usage(app: AppHandle, root: String) -> Result<Option<usage::show::RepoUsage>, String> {
    usage_query(&app, |conn, input, _| usage::show::repo_usage(conn, input, &root))
}

/// Opens System Settings at Files and Folders. The webview sends no argument, so it cannot choose what is opened.
#[tauri::command]
fn open_privacy_settings() -> Result<(), String> {
    tauri_plugin_opener::open_url(usage::permissions::PRIVACY_SETTINGS_URL, None::<&str>)
        .map_err(|_| "open_privacy_settings_failed".to_string())
}

#[tauri::command]
fn get_inventory(app: AppHandle) -> Result<Inventory, String> {
    run_scan(app)
}

/// The search palette's query. Ranked by the index, snippets marked with
/// `search::MARK_OPEN`/`MARK_CLOSE`; `total` is the backend's count.
#[tauri::command]
fn search_assets(app: AppHandle, query: String, limit: Option<usize>) -> Result<search::SearchResponse, String> {
    search::search(&get_db_path(&app), &query, limit.unwrap_or(50)).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_asset_counts(
    app: AppHandle,
    root: Option<String>,
    grouping: Option<scanner::Grouping>,
) -> Result<crate::domain::AssetCounts, String> {
    let db_path = get_db_path(&app);
    // `App.tsx`'s global-scope caller (`refreshGlobalCounts`) passes the MCP
    // server list's grouping toggle; the repo-scope caller (`fetchRepoCounts`)
    // deliberately does not, since `get_mcp_servers` is machine-global and a
    // repo's Tools rows never regroup (see that call site's own comment).
    // Absent, today's per-registration behaviour holds.
    scanner::count_assets(&db_path, root.as_deref(), grouping.unwrap_or(scanner::Grouping::PerRegistration))
}

#[tauri::command]
fn get_tree_counts(app: AppHandle) -> Result<crate::domain::TreeCounts, String> {
    let db_path = get_db_path(&app);
    scanner::count_tree_assets(&db_path)
}

#[tauri::command]
fn export_preferences(app: AppHandle, target_path: String) -> Result<(), String> {
    let store = get_store(&app)?;
    store
        .export_store(Path::new(&target_path))
        .map_err(|e| e.to_string())?;
    track_event(app, "settings_export", serde_json::json!({}));
    Ok(())
}

/// `(async)`: the import waits up to 30 s for another writer's lock.
#[tauri::command(async)]
fn import_preferences(app: AppHandle, source_path: String) -> Result<(), String> {
    let store = get_store(&app)?;
    store
        .import_store(Path::new(&source_path))
        .map_err(|e| e.to_string())?;
    track_event(app, "settings_import", serde_json::json!({}));
    Ok(())
}

#[tauri::command]
fn get_scan_status() -> scan::status::ScanStatus {
    scan::status::get_status()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // Dev-only automation bridge for tauri-mcp; never registered in release builds.
    // Localhost only: the bridge's default binds 0.0.0.0, and it records every
    // `invoke` argument, so a key typed into a dev build would be readable from the LAN.
    #[cfg(debug_assertions)]
    {
        builder = builder.plugin(tauri_plugin_mcp_bridge::init_with_config(tauri_plugin_mcp_bridge::Config::localhost_only()));
    }
    // A debug build starts without taking the front: tao activates the app at
    // launch and the window's `focus` makes it key, and both are off here.
    // `tauri.conf.json` is untouched, so the release window keeps both.
    let mut context = tauri::generate_context!();
    if !dev_icon::launch_focus(cfg!(debug_assertions), dev_focus_override()) {
        #[cfg(target_os = "macos")]
        {
            builder = builder.activate_ignoring_other_apps(false);
        }
        for window in context.config_mut().app.windows.iter_mut() {
            window.focus = false;
        }
    }
    builder
        .manage(ScanManager::default())
        .manage(McpLaunches::default())
        .manage(agent::run::Runs::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        // Info globally (kills tao/hyper TRACE spam), Debug for our own
        // crate. 5MB × 3 rotated files so Copy Diagnostics has real history
        // to export — the 40KB discard-on-rotate default self-wipes in
        // minutes.
        .plugin(tauri_plugin_log::Builder::new()
            .level(log::LevelFilter::Info)
            .level_for("tauri_app_lib", log::LevelFilter::Debug)
            .max_file_size(5_000_000)
            .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
            .timezone_strategy(tauri_plugin_log::TimezoneStrategy::UseLocal)
            .targets([
                tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
                tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir { file_name: None }),
            ]).build())
        .setup(|app| {
            let handle = app.handle();
            scan::status::set_app_handle(handle.clone());

            // Name the window after the build it came from. Dev-only in
            // effect: `window_title(false)` is what tauri.conf.json already
            // set, so a release build renames itself to the same string.
            // See src/dev_icon.rs for why the window, not just the Dock tile,
            // has to carry this.
            if let Some(window) = app.get_webview_window("main") {
                // The saved light/dark choice goes to the window before the
                // page loads: the vibrancy material under the transparent
                // webview follows the window's appearance, and the page's own
                // `setTheme` arrives about 0.28 s late (window_theme.rs).
                if let Ok(store) = get_store(handle) {
                    let saved = store.get_preference("theme").ok().flatten();
                    if let Some(theme) = window_theme::startup_theme(saved.as_deref()) {
                        let _ = window.set_theme(Some(theme));
                    }
                }
                let title = dev_icon::window_title(cfg!(debug_assertions));
                // A title change makes AppKit re-lay out the titlebar, which
                // drops `trafficLightPosition` back to the OS default
                // (tauri-apps/tauri#13044). tao re-applies the inset from its
                // view's drawRect, and nothing redraws that view until the
                // window is resized — so in the dev build, whose title differs
                // from the config's, the lights sat 4.5pt above every cap's
                // baseline (measured 2026-08-28: 15.75pt vs 20.25pt; the
                // release build, renaming itself to the string the config
                // already set, was untouched at 19.75pt). Tauri's `set_title`
                // dispatches the change to the main queue asynchronously, so a
                // redraw requested after it runs first and re-applies nothing;
                // set the title synchronously through AppKit instead, then ask
                // for the redraw, so the re-apply follows the re-layout.
                // Before any press can reach the band: the drag needs the real
                // mouse-down cached as AppKit delivers it (window_drag.rs).
                #[cfg(target_os = "macos")]
                window_drag::install_press_monitor();
                #[cfg(target_os = "macos")]
                match (window.ns_window(), window.ns_view()) {
                    (Ok(ns_window), Ok(ns_view)) => {
                        // SAFETY: both pointers are tao's objects for this
                        // window, alive as long as it is, and setup runs on
                        // the main thread, which AppKit requires here.
                        unsafe {
                            let ns_window = &*(ns_window as *const objc2_app_kit::NSWindow);
                            ns_window.setTitle(&objc2_foundation::NSString::from_str(title));
                            let ns_view = &*(ns_view as *const objc2_app_kit::NSView);
                            ns_view.setNeedsDisplay(true);
                        }
                    }
                    _ => {
                        let _ = window.set_title(title);
                    }
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = window.set_title(title);
                }
            }

            // Before the webview can ask for a scan: finish or discard an install a killed run left, and sweep old staging.
            skill_source::recover::at_start(&skill_places(handle), &app_data_dir(handle), now_ms());
            let live_runs = app.state::<agent::run::Runs>();
            agent::run::sweep_interrupted(&server_places(handle).agent_runs, &live_runs);

            // Native menu (update check + diagnostics), then the updater's
            // silent launch check and periodic re-check.
            menu::install(app)?;
            updates::spawn_background_checks(handle.clone());
            engine_status::latest::spawn_daily(handle.clone());
            if let Ok(store) = get_store(handle) {
                let crash = store.get_preference("consent_crash").ok().flatten().unwrap_or_default() == "true";
                let usage = usage_consent_from_stored(store.get_preference("consent_usage").ok().flatten());

                CRASH_CONSENT_ENABLED.store(crash, Ordering::SeqCst);
                USAGE_CONSENT_ENABLED.store(usage, Ordering::SeqCst);

                init_sentry_client(crash);
            }

            // Counts calls from session files in the background once onboarding is finished, until counting is turned off.
            let (announcer, reporter) = (handle.clone(), handle.clone());
            app.manage(usage::worker::spawn(
                get_db_path(handle),
                usage::tail::roots(&scanner::get_home_dir()),
                move || {
                    let _ = announcer.emit("usage-changed", ());
                },
                move |progress| {
                    let _ = reporter.emit("usage-progress", progress);
                },
            ));

            let next = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                next(info);
                if let Some(client) = sentry::Hub::current().client() {
                    client.flush(Some(std::time::Duration::from_secs(2)));
                }
            }));

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            track_screen_view,
            link_directory,
            unlink_directory,
            mcp_cached_probe,
            get_mcp_processes,
            get_mcp_servers,
            get_mcp_coverage,
            get_engine_context,
            get_engine_contexts,
            get_mcp_add_targets,
            get_engine_status,
            start_agent_run,
            cancel_agent_run,
            list_agent_threads,
            get_agent_thread,
            get_skill_sources,
            propose_skill_update,
            read_install_file,
            set_ai_key,
            clear_ai_key,
            get_ai_key_status,
            list_ai_models,
            set_ai_model,
            set_agent_provider,
            get_agent_setup,
            set_mcp_server_enabled,
            undo_mcp_switch,
            search_mcp_registry,
            get_mcp_registry_entry,
            get_mcp_server_entry,
            check_new_server,
            add_mcp_server,
            remove_mcp_server,
            measure_engine_context,
            get_kept_off_servers,
            get_skill_switch,
            set_skill_enabled,
            undo_skill_switch,
            get_kept_skills,
            get_recent_changes,
            undo_recent_change,
            restore_backup,
            list_profiles,
            save_profile,
            delete_profile,
            preview_profile,
            load_profile,
            undo_profile_load,
            get_gh_skills,
            update_gh_skill,
            get_claude_plugins,
            change_claude_plugin,
            add_plugin_marketplace,
            remove_plugin_marketplace,
            undo_vendor_change,
            redo_vendor_change,
            list_mcp_proposals,
            decide_mcp_proposal,
            undo_mcp_proposal,
            get_linked_directories,
            run_scan,
            get_inventory,
            search_assets,
            get_asset_counts,
            read_asset_body,
            list_asset_dir,
            get_tree_counts,
            link_graph,
            get_asset_annotations,
            get_engine_kinds,
            resolve_asset_keys,
            get_skill_budgets,
            deploy_asset,
            check_deploy_target,
            execute_deploy,
            start_scan,
            check_broad_root,
            get_rule_sections,
            execute_deploy_merged_rule,
            get_rules_target_memory,
            set_rules_target_memory,
            clear_rules_target_memory,
            get_preference,
            set_preference,
            get_usage_state,
            get_usage_progress,
            clear_usage_history,
            get_permission_report,
            open_privacy_settings,
            get_asset_usage,
            get_unused_assets,
            get_repo_usage,
            editors::detect_editors,
            editors::known_editor_names,
            editors::open_in_editor,
            editors::path_exists,
            export_preferences,
            import_preferences,
            remove_deployed_asset,
            get_scan_status,
            get_detected_engines,
            get_known_engines,
            get_known_engine_locations,
            copy_diagnostics,
            report_unmapped_engine,
            window_drag::start_window_drag
        ])
        .build(context)
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // tao exits the process with `std::process::exit`, so no destructor runs and
            // an agent run's `claude` child and its server would outlive the app. Not
            // unit testable (it needs a live event loop); `kill_live_group` is tested. `Exit`
            // only: an `ExitRequested` the app prevents would have killed a run for nothing.
            tauri::RunEvent::Exit => {
                use tauri::Manager;
                app.state::<agent::run::Runs>().kill_live_group();
            }

            // Tauri sets the dev Dock icon from bundle.icon while converting the
            // runtime's Ready event, so ours has to land after that — setup() is
            // too early and gets overwritten. See src/dev_icon.rs.
            tauri::RunEvent::Ready => dev_icon::install(),

            // The dev icon is resolved for the appearance current at the time it
            // was fetched, so it has to be re-fetched when the system flips.
            tauri::RunEvent::WindowEvent {
                event: tauri::WindowEvent::ThemeChanged(_),
                ..
            } => dev_icon::install(),

            _ => {}
        });
}

#[cfg(test)]
mod deploy_target_tests {
    use super::{links_to_source, resolve_target_path};
    use std::fs;
    use std::path::Path;

    #[test]
    fn mirrors_the_path_relative_to_a_known_root() {
        let roots = vec!["/home/me/.agents".to_string()];
        let target = resolve_target_path(
            "/home/me/.agents/skills/agent-browser/SKILL.md",
            "/work/mei-recipes",
            &roots,
        )
        .expect("an explicitly linked dir must resolve");
        assert_eq!(
            target,
            Path::new("/work/mei-recipes/skills/agent-browser/SKILL.md")
        );
    }

    #[test]
    fn falls_back_to_the_engine_folder_the_source_lives_under() {
        let target = resolve_target_path(
            "/home/me/.claude/skills/agent-browser",
            "/work/mei-recipes",
            &[],
        )
        .expect("a source under a known agent root must resolve");
        assert_eq!(
            target,
            Path::new("/work/mei-recipes/.claude/agent-browser")
        );
    }

    #[test]
    fn a_symlink_pointing_at_the_source_is_recognised_as_already_linked() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("SKILL.md");
        fs::write(&source, "body").unwrap();
        let link = dir.path().join("linked");
        std::os::unix::fs::symlink(&source, &link).unwrap();

        assert!(links_to_source(&link, &source));
    }

    #[test]
    fn a_plain_copy_is_not_a_link_even_with_identical_contents() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("SKILL.md");
        fs::write(&source, "body").unwrap();
        let copy = dir.path().join("copy.md");
        fs::write(&copy, "body").unwrap();

        // Replacing a copy is a real change; the panel must still offer it.
        assert!(!links_to_source(&copy, &source));
    }

    #[test]
    fn a_symlink_to_some_other_file_is_not_a_link_to_this_source() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("ours.md");
        let other = dir.path().join("theirs.md");
        fs::write(&source, "a").unwrap();
        fs::write(&other, "b").unwrap();
        let link = dir.path().join("linked");
        std::os::unix::fs::symlink(&other, &link).unwrap();

        assert!(!links_to_source(&link, &source));
    }

    #[test]
    fn a_broken_symlink_is_not_reported_as_already_linked() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("SKILL.md");
        fs::write(&source, "body").unwrap();
        let link = dir.path().join("linked");
        std::os::unix::fs::symlink(dir.path().join("gone.md"), &link).unwrap();

        // It still occupies the destination, so it is a collision — but it is
        // emphatically not the job already done.
        assert!(!links_to_source(&link, &source));
        assert!(fs::symlink_metadata(&link).is_ok());
    }

    #[test]
    fn nothing_at_the_destination_is_not_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("SKILL.md");
        fs::write(&source, "body").unwrap();

        assert!(!links_to_source(&dir.path().join("absent"), &source));
    }
}

#[cfg(test)]
mod asset_body_tests {
    use super::{document_for, is_within_known_root};
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn a_skill_folder_resolves_to_the_document_inside_it() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("agent-browser");
        fs::create_dir(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "body").unwrap();

        // The scanner identifies a skill by its folder, so this is the path
        // the panel hands over; reading it directly is EISDIR.
        assert_eq!(document_for(&skill), Some(skill.join("SKILL.md")));
    }

    #[test]
    fn a_file_is_its_own_document() {
        let dir = tempfile::tempdir().unwrap();
        let rule = dir.path().join("CLAUDE.md");
        fs::write(&rule, "body").unwrap();

        assert_eq!(document_for(&rule), Some(rule));
    }

    #[test]
    fn a_folder_with_no_skill_document_resolves_to_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("scripts");
        fs::create_dir(&empty).unwrap();

        // Better a plain "no document here" than reading the directory and
        // reporting that it is not text.
        assert_eq!(document_for(&empty), None);
    }

    #[test]
    fn a_directory_named_skill_md_is_not_a_document() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("odd");
        fs::create_dir_all(skill.join("SKILL.md")).unwrap();

        assert_eq!(document_for(&skill), None);
    }

    #[test]
    fn accepts_a_file_inside_a_scanned_root() {
        let roots = vec![PathBuf::from("/home/me/.claude")];
        assert!(is_within_known_root(
            Path::new("/home/me/.claude/skills/agent-browser/SKILL.md"),
            &roots
        ));
    }

    #[test]
    fn rejects_a_file_outside_every_root() {
        let roots = vec![PathBuf::from("/home/me/.claude")];
        assert!(!is_within_known_root(Path::new("/etc/passwd"), &roots));
        assert!(!is_within_known_root(
            Path::new("/home/me/.ssh/id_rsa"),
            &roots
        ));
    }

    #[test]
    fn compares_whole_components_so_a_sibling_prefix_does_not_match() {
        let roots = vec![PathBuf::from("/srv/data")];
        assert!(!is_within_known_root(
            Path::new("/srv/database/secret.md"),
            &roots
        ));
    }

    #[test]
    fn accepts_a_file_in_any_one_of_several_roots() {
        let roots = vec![
            PathBuf::from("/home/me/.claude"),
            PathBuf::from("/home/me/Work/repo"),
        ];
        assert!(is_within_known_root(
            Path::new("/home/me/Work/repo/.claude/skills/x/SKILL.md"),
            &roots
        ));
    }

    #[test]
    fn rejects_everything_when_no_root_is_known() {
        assert!(!is_within_known_root(Path::new("/home/me/a.md"), &[]));
    }

    #[test]
    fn the_shared_agents_container_is_a_root_the_reader_accepts() {
        // An engine's skills/ is commonly a symlink into ~/.agents, and the
        // scanner records those assets under the container they resolve to.
        // Leaving it out of the reader's roots refused every one of them.
        let roots = crate::scanner::global_asset_roots();
        assert!(
            roots.iter().any(|root| root.ends_with(".agents")),
            "expected ~/.agents among {roots:?}"
        );
    }

    #[test]
    fn the_reader_and_the_scanner_agree_on_which_folders_are_ours() {
        // Two lists that must never drift: one decides what may be read, the
        // other what may not be unlinked.
        let readable = crate::scanner::global_asset_roots();
        let protected: Vec<_> = crate::scanner::protected_roots()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(readable, protected);
    }
}

#[cfg(test)]
mod unmapped_engine_tests {
    use super::{sanitise_engine_key, unmapped_engine_payload};

    #[test]
    fn accepts_a_backend_shaped_key_and_lowercases_it() {
        assert_eq!(sanitise_engine_key(" Kiro "), Some("kiro".to_string()));
        assert_eq!(sanitise_engine_key("claude-code"), Some("claude-code".to_string()));
        assert_eq!(sanitise_engine_key("claude_desktop"), Some("claude_desktop".to_string()));
        assert_eq!(sanitise_engine_key("claude.ai"), Some("claude.ai".to_string()));
        assert_eq!(sanitise_engine_key(&"k".repeat(48)), Some("k".repeat(48)));
    }

    #[test]
    fn drops_anything_that_is_not_a_key() {
        assert_eq!(sanitise_engine_key(""), None);
        assert_eq!(sanitise_engine_key("   "), None);
        assert_eq!(sanitise_engine_key("../etc/passwd"), None);
        assert_eq!(sanitise_engine_key("/Users/k/.claude"), None);
        assert_eq!(sanitise_engine_key("Claude Code"), None);
        assert_eq!(sanitise_engine_key(&"k".repeat(49)), None);
    }

    #[test]
    fn payload_carries_the_key_and_an_optional_trimmed_truncated_name() {
        assert_eq!(
            unmapped_engine_payload("kiro", None),
            serde_json::json!({ "engine_key": "kiro" })
        );
        assert_eq!(
            unmapped_engine_payload("kiro", Some("   ")),
            serde_json::json!({ "engine_key": "kiro" })
        );
        assert_eq!(
            unmapped_engine_payload("kiro", Some(" Kiro IDE ")),
            serde_json::json!({ "engine_key": "kiro", "engine_name": "Kiro IDE" })
        );
        let long = "n".repeat(100);
        let p = unmapped_engine_payload("kiro", Some(&long));
        assert_eq!(p["engine_name"].as_str().unwrap().chars().count(), 64);
    }

    #[test]
    fn payload_never_carries_a_path_as_a_name() {
        let p = unmapped_engine_payload("kiro", Some("/Users/k/.kiro"));
        assert_eq!(p, serde_json::json!({ "engine_key": "kiro" }));
        let p = unmapped_engine_payload("kiro", Some("C:\\Users\\k"));
        assert_eq!(p, serde_json::json!({ "engine_key": "kiro" }));
    }
}

#[cfg(test)]
mod get_mcp_servers_tests {
    use super::mcp_server_rows_for;

    /// `run_scan`'s machine pass filters `ScopeTier::Local` out before it
    /// reaches the profile (`scanner.rs`, the machine-level MCP registration
    /// loop) because a local-tier registration in `~/.claude.json` belongs to
    /// one repository, not the global store. `get_mcp_servers` reads the same
    /// `discover_machine` output but skipped that filter, so a project-local
    /// server leaked into the Global list's rows while the backend-owned
    /// header count (which does exclude Local) did not count it — a header
    /// reading 1 with three rows underneath. `tests/fixtures/mcp_home/.claude.json`
    /// already carries exactly this shape: three user-scope servers under
    /// `mcpServers`, plus `repo-local` and `stray` under two different
    /// `projects.*.mcpServers` entries — the shape `claude mcp add -s local`
    /// writes.
    /// §6.3 state 9's override note was a dead surface. `project_override`
    /// is computed INSIDE `group_servers`, from the registrations it is
    /// handed — and `mcp_server_rows_for` stripped every `ScopeTier::Local`
    /// registration before handing them over, so no row on a real machine
    /// could ever carry one, however many project pins the user had. Both
    /// of the field's own tests call `group_servers` directly, which is
    /// exactly why a whole dead surface stayed green; this one goes through
    /// the command's core, where the filter lives.
    ///
    /// A Local registration still gets no row and joins no count — the list
    /// is the machine-wide population. Its only job here is the note.
    #[test]
    fn a_project_pin_of_a_user_scope_name_reaches_the_list_as_an_override() {
        let home = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            home.path().join(".claude.json"),
            r#"{
              "mcpServers": {
                "tauri": { "command": "npx", "args": ["-y", "@tauri/mcp@2.9.1"] }
              },
              "projects": {
                "/opt/repos/hanger-ai": {
                  "mcpServers": {
                    "tauri": { "command": "npx", "args": ["-y", "@tauri/mcp@latest"] }
                  }
                }
              }
            }"#,
        )
        .expect("write");

        let rows = mcp_server_rows_for(home.path(), |_| None);
        let tauri = rows
            .iter()
            .find(|r| r.name == "tauri")
            .expect("the user-scope server must still be a row");
        assert_eq!(
            tauri.project_override,
            Some("<sanitised>/hanger-ai".to_string()),
            "the project pin never reached group_servers, so the note can never render"
        );
        assert_eq!(
            tauri.registration_count, 1,
            "the Local registration explains the row; it does not join it"
        );
    }

    #[test]
    fn local_tier_servers_do_not_reach_the_global_server_list() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/mcp_home");

        let rows = mcp_server_rows_for(&fixture, |_| None);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();

        assert!(names.contains(&"chrome-devtools"), "user-scope server missing: {:?}", names);
        assert!(names.contains(&"tauri"), "user-scope server missing: {:?}", names);
        assert!(
            !names.contains(&"repo-local"),
            "local-tier server leaked into the global list: {:?}",
            names
        );
        assert!(
            !names.contains(&"stray"),
            "local-tier server leaked into the global list: {:?}",
            names
        );
    }
}

#[cfg(test)]
mod cli_program_tests {
    use super::cli_program;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn finds_the_table_command_on_the_path_and_only_for_a_listed_engine() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("claude");
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = dir.path().to_str().unwrap();
        assert_eq!(cli_program("claude-code", path), Some(bin));
        assert_eq!(cli_program("not-an-engine", path), None);
    }
}

#[cfg(test)]
mod listed_tool_count_tests {
    use super::{listed_tool_count, preferences};
    use crate::mcp::probe::{ProbeResult, ProbedTool};

    #[test]
    fn an_empty_list_gives_no_count_and_a_listed_one_gives_its_length() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("hanger.db");
        let put = |key: &str, result: ProbeResult| {
            preferences::put_probe_result(&db, key, &result, None, None, None).unwrap()
        };
        let tool = |name: &str| ProbedTool { name: name.to_string(), description: None };
        // "failed" is the body of the private `ProbeResult::failed`. "no list" is what the producer stores when `tools/list`
        // is answered with no `result.tools`: no error, no tools.
        put("failed", ProbeResult { error: Some("The server closed its output before answering".into()), ..Default::default() });
        put("no list", ProbeResult::default());
        put("two", ProbeResult { tools: vec![tool("a"), tool("b")], ..Default::default() });

        assert_eq!(listed_tool_count(&db, "failed"), None);
        assert_eq!(listed_tool_count(&db, "no list"), None);
        assert_eq!(listed_tool_count(&db, "two"), Some(2));
        assert_eq!(listed_tool_count(&db, "never asked"), None);
    }
}
