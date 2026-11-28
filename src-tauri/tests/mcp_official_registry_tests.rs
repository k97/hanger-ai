//! The official MCP Registry client: record to pinned entry, and the HTTP edges.

use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri_app_lib::mcp::official_registry::{
    entry, entry_within, search, search_within, suggested_name, to_new_server, RegistryError, RegistryRefusal,
};
use tauri_app_lib::mcp::switch::entry::{EnvRef, HeaderRef, HeaderScheme, Launch, UrlTransport};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const OFFICIAL: &str = "io.modelcontextprotocol.registry/official";

fn fixture(name: &str) -> Value {
    let p = format!("{}/tests/fixtures/official_registry/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn pkg(r: &mut Value) -> &mut Value {
    &mut r["server"]["packages"][0]
}

#[test]
fn npm_maps_to_a_pinned_npx() {
    let s = to_new_server(&fixture("record_npm.json")).unwrap();
    assert_eq!(s.name, "weather");
    assert_eq!(s.launch, Launch::Command { command: "npx".into(), args: vec!["-y".into(), "@example/weather-mcp@1.4.2".into()] });
    // WEATHER_UNITS is neither required nor secret, so it is left out.
    assert_eq!(s.env, vec![EnvRef { key: "WEATHER_API_KEY".into(), var: "WEATHER_API_KEY".into() }]);
    assert!(s.headers.is_empty());
}

#[test]
fn pypi_maps_to_a_pinned_uvx() {
    let s = to_new_server(&fixture("record_pypi.json")).unwrap();
    assert_eq!(s.launch, Launch::Command { command: "uvx".into(), args: vec!["mcp-server-time==0.6.2".into()] });
}

#[test]
fn a_remote_maps_to_a_url_entry() {
    let s = to_new_server(&fixture("record_remote.json")).unwrap();
    assert_eq!(s.launch, Launch::Url { url: "https://api.example.com/mcp".into(), transport: UrlTransport::StreamableHttp });
    assert_eq!(s.headers, vec![HeaderRef { name: "Authorization".into(), var: "AUTHORIZATION".into(), scheme: HeaderScheme::Raw }]);
}

#[test]
fn a_package_wins_over_a_remote() {
    let mut r = fixture("record_npm.json");
    r["server"]["remotes"] = fixture("record_remote.json")["server"]["remotes"].clone();
    let pypi = fixture("record_pypi.json")["server"]["packages"][0].clone();
    r["server"]["packages"] = json!([pypi, r["server"]["packages"][0].clone()]);
    // pypi is listed first but npm outranks it.
    let Launch::Command { command, .. } = to_new_server(&r).unwrap().launch else { panic!() };
    assert_eq!(command, "npx");
    r["server"]["packages"].as_array_mut().unwrap().pop();
    let Launch::Command { command, .. } = to_new_server(&r).unwrap().launch else { panic!() };
    assert_eq!(command, "uvx");
    r["server"].as_object_mut().unwrap().remove("packages");
    assert!(matches!(to_new_server(&r).unwrap().launch, Launch::Url { .. }));
}

fn args_of(r: &Value) -> Vec<String> {
    let Launch::Command { args, .. } = to_new_server(r).unwrap().launch else { panic!() };
    args
}

#[test]
fn a_runtime_argument_goes_to_the_runner_before_the_package() {
    // Forced edit: this test used to pin the runtime argument after the package.
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["runtimeArguments"] = json!([{"type":"named","name":"--node-options","value":"--no-warnings"},{"type":"positional","value":"-y"}]);
    assert_eq!(args_of(&r), vec!["-y", "--node-options", "--no-warnings", "@example/weather-mcp@1.4.2"]);
    let mut r = fixture("record_pypi.json");
    pkg(&mut r)["runtimeArguments"] = json!([{"type":"positional","value":"--quiet"}]);
    assert_eq!(args_of(&r), vec!["--quiet", "mcp-server-time==0.6.2"]);
}

#[test]
fn the_real_shape_does_not_repeat_dash_y_and_appends_package_arguments() {
    let r = fixture("record_args.json");
    assert_eq!(args_of(&r), vec!["-y", "@example/files-mcp@1.2.29", "--allowed-directories", "/srv/data"]);
}

#[test]
fn a_required_package_argument_without_a_value_is_refused_even_with_a_default() {
    for arg in [json!({"type":"named","name":"port","isRequired":true}), json!({"type":"named","name":"port","isRequired":true,"default":"8089"})] {
        let mut r = fixture("record_npm.json");
        pkg(&mut r)["packageArguments"] = json!([arg]);
        assert_eq!(to_new_server(&r), Err(RegistryRefusal::NeedsRuntimeArgument));
    }
}

#[test]
fn a_package_argument_name_that_starts_with_a_dash_is_used_as_is_and_optional_ones_are_left_out() {
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["packageArguments"] = json!([{"type":"named","name":"-p","isRequired":true,"value":"1"},{"type":"positional","value":"x","isRequired":true},{"type":"named","name":"v"}]);
    assert_eq!(args_of(&r), vec!["-y", "@example/weather-mcp@1.4.2", "-p", "1", "x"]);
}

#[test]
fn a_named_argument_with_no_name_is_refused() {
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["packageArguments"] = json!([{"type":"named","isRequired":true,"value":"1"}]);
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NeedsRuntimeArgument));
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["runtimeArguments"] = json!([{"type":"named","value":"1"}]);
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NeedsRuntimeArgument));
}

#[test]
fn remote_url_problems_are_refused() {
    let mut r = fixture("record_remote.json");
    r["server"]["remotes"][0].as_object_mut().unwrap().remove("url");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NothingToRun));
    let mut r = fixture("record_remote.json");
    r["server"]["remotes"][0]["url"] = json!("https://{tenant}.example.com/mcp");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NeedsRuntimeArgument));
}

#[test]
fn an_oci_package_with_a_remote_maps_the_remote() {
    let mut r = fixture("record_remote.json");
    r["server"]["packages"] = json!([{"registryType":"oci","identifier":"example.com/img","version":"1.0.0","transport":{"type":"stdio"}}]);
    assert!(matches!(to_new_server(&r).unwrap().launch, Launch::Url { .. }));
}

#[test]
fn refusals() {
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["registryType"] = json!("oci");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::UnsupportedPackageType));

    let mut r = fixture("record_npm.json");
    pkg(&mut r)["version"] = json!("^1.0.0");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NotExactVersion));

    let mut r = fixture("record_npm.json");
    r["_meta"][OFFICIAL]["status"] = json!("deprecated");
    pkg(&mut r)["version"] = json!("^1.0.0");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NotActive), "status is checked first");

    let mut r = fixture("record_npm.json");
    pkg(&mut r)["transport"] = json!({"type":"http","url":"https://api.example.com"});
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NotStdio));

    let mut r = fixture("record_npm.json");
    pkg(&mut r)["runtimeArguments"] = json!([{"type":"named","name":"--root","isRequired":true}]);
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NeedsRuntimeArgument));

    let mut r = fixture("record_npm.json");
    r["server"].as_object_mut().unwrap().remove("packages");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::NothingToRun));

    let mut r = fixture("record_remote.json");
    r["server"]["remotes"][0]["type"] = json!("websocket");
    assert_eq!(to_new_server(&r), Err(RegistryRefusal::UnsupportedPackageType));
}

#[test]
fn refusal_and_error_codes_are_stable() {
    assert_eq!(RegistryRefusal::NeedsRuntimeArgument.code(), "needs_runtime_argument");
    assert_eq!(RegistryRefusal::NothingToRun.code(), "nothing_to_run");
    assert_eq!(RegistryError::BadStatus.code(), "registry_bad_status");
}

/// Serves one canned response, recording the request line. `None` never answers.
async fn stub(status: u16, body: Option<String>) -> (String, Arc<Mutex<String>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v0.1", l.local_addr().unwrap());
    let line = Arc::new(Mutex::new(String::new()));
    let rec = line.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let rec = rec.clone();
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                *rec.lock().unwrap() = req.lines().next().unwrap_or("").trim_end_matches(" HTTP/1.1").to_string();
                let Some(b) = body else { tokio::time::sleep(Duration::from_secs(30)).await; return };
                let resp = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
                let _ = s.write_all(resp.as_bytes()).await;
            });
        }
    });
    (base, line)
}

#[tokio::test]
async fn search_asks_v0_1_for_latest_and_keeps_active() {
    let (base, line) = stub(200, Some(fixture("search_page.json").to_string())).await;
    let out = search(&base, "weather", None).await.unwrap();
    assert_eq!(*line.lock().unwrap(), "GET /v0.1/servers?search=weather&version=latest&limit=30");
    assert_eq!(out.results.len(), 2);
    assert_eq!(out.results[0].registry_name, "io.github.example/weather");
    assert_eq!((out.results[0].kind.as_str(), out.results[0].refused), ("npm", None));
    assert_eq!(out.results[0].published_at.as_deref(), Some("2026-01-01T00:00:00Z"));
    assert_eq!(out.results[0].repository_url.as_deref(), Some("https://github.com/example/weather"));
    assert_eq!((out.results[1].kind.as_str(), out.results[1].refused), ("oci", Some("unsupported_package_type")));
    assert_eq!(out.next_cursor.as_deref(), Some("io.github.example/oci:1.0.0"));
}

#[tokio::test]
async fn search_encodes_the_query_and_sends_the_cursor() {
    let (base, line) = stub(200, Some(fixture("search_page.json").to_string())).await;
    search(&base, "a b&c", Some("x:1")).await.unwrap();
    assert_eq!(*line.lock().unwrap(), "GET /v0.1/servers?search=a+b%26c&version=latest&limit=30&cursor=x%3A1");
}

#[tokio::test]
async fn entry_encodes_the_name() {
    let (base, line) = stub(200, Some(fixture("record_npm.json").to_string())).await;
    let s = entry(&base, "io.github.example/weather", "1.4.2").await.unwrap().unwrap();
    assert_eq!(*line.lock().unwrap(), "GET /v0.1/servers/io.github.example%2Fweather/versions/1.4.2");
    assert_eq!(s.name, "weather");
}

#[tokio::test]
async fn entry_rechecks_status() {
    let mut r = fixture("record_npm.json");
    r["_meta"][OFFICIAL]["status"] = json!("deleted");
    let (base, _) = stub(200, Some(r.to_string())).await;
    assert_eq!(entry(&base, "io.github.example/weather", "1.4.2").await.unwrap(), Err(RegistryRefusal::NotActive));
}

#[tokio::test]
async fn failures_have_their_own_codes() {
    let (base, _) = stub(500, Some("secret body".into())).await;
    assert_eq!(search(&base, "x", None).await.unwrap_err(), RegistryError::BadStatus);
    let (base, _) = stub(200, Some("not json".into())).await;
    assert_eq!(search(&base, "x", None).await.unwrap_err(), RegistryError::Unparseable);
    let (base, _) = stub(200, None).await;
    assert_eq!(search_within(&base, "x", None, Duration::from_millis(200)).await.unwrap_err(), RegistryError::Unreachable);
    assert_eq!(entry_within(&base, "a/b", "1.0.0", Duration::from_millis(200)).await.unwrap_err(), RegistryError::Unreachable);
}

#[test]
fn a_generic_last_segment_gives_way_to_the_name_before_it() {
    for (name, key) in [
        ("io.github.example/weather", "weather"),
        ("com.githubcard/mcp", "githubcard"),
        ("io.github.acme/mcp-server", "acme"),
        ("io.github.acme/weather", "weather"),
        ("io.github.org/repo/mcp", "repo"),
        ("io.github.org/Repo/MCP-Server", "Repo"),
        ("io.github.org/mcp/server", "org"),
        ("mcp/server", "server"),
        ("weather", "weather"),
        ("", ""),
        // Empty segments and labels are skipped, not returned.
        ("com./mcp", "com"),
        ("a//mcp", "a"),
        ("//weather", "weather"),
        // A refused result falls back to the last non-empty segment.
        ("io.-x/mcp", "mcp"),
        ("io.github.-x/server", "server"),
    ] {
        assert_eq!(suggested_name(name), key, "{name}");
    }
}

/// A runtime argument can name another package (`npx --package other@latest`), which `unpinned_finding` reads in place of
/// the one the record pinned. The pin must hold for what actually runs.
#[test]
fn a_runtime_argument_that_repoints_the_package_is_not_exact() {
    for (name, value) in [("--package", "other@latest"), ("--package", "other"), ("-p", "other@^1.0.0")] {
        let mut r = fixture("record_npm.json");
        pkg(&mut r)["runtimeArguments"] = json!([{"type":"named","name":name,"value":value}]);
        assert_eq!(to_new_server(&r).unwrap_err(), RegistryRefusal::NotExactVersion, "{name} {value}");
    }
    // A runtime argument that leaves the package alone, and a pinned re-point, are still accepted.
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["runtimeArguments"] = json!([{"type":"named","name":"--package","value":"other@2.0.0"}]);
    assert!(to_new_server(&r).is_ok());
    let mut r = fixture("record_npm.json");
    pkg(&mut r)["registryType"] = json!("pypi");
    pkg(&mut r)["runtimeArguments"] = json!([{"type":"named","name":"--from","value":"other"}]);
    assert_eq!(to_new_server(&r).unwrap_err(), RegistryRefusal::NotExactVersion);
}
