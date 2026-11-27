//! The neutral new-server entry: names only, never a value.

use tauri_app_lib::mcp::switch::entry::{
    check, name_is_refused, render, EntryError, EnvRef, HeaderRef, HeaderScheme, Launch, NewServer,
    UrlTransport,
};
use serde_json::json;

fn server(name: &str, env_var: &str, headers: Vec<HeaderRef>) -> NewServer {
    // Headers only fit a URL launch and env only a command one.
    if !headers.is_empty() {
        let launch = Launch::Url { url: "https://a.example/mcp".into(), transport: UrlTransport::StreamableHttp };
        return NewServer { name: name.into(), launch, env: vec![], headers };
    }
    NewServer {
        name: name.into(),
        launch: Launch::Command { command: "npx".into(), args: vec![] },
        env: vec![EnvRef { key: "K".into(), var: env_var.into() }],
        headers,
    }
}

#[test]
fn the_form_shape_deserialises() {
    let json = r#"{"name":"weather","launch":{"kind":"command","command":"npx","args":["-y","@example/weather-mcp@1.4.2"]},"env":[{"key":"WEATHER_API_KEY","var":"WEATHER_API_KEY"}],"headers":[]}"#;
    let got: NewServer = serde_json::from_str(json).unwrap();
    assert_eq!(
        got,
        NewServer {
            name: "weather".into(),
            launch: Launch::Command {
                command: "npx".into(),
                args: vec!["-y".into(), "@example/weather-mcp@1.4.2".into()],
            },
            env: vec![EnvRef { key: "WEATHER_API_KEY".into(), var: "WEATHER_API_KEY".into() }],
            headers: vec![],
        }
    );
}

#[test]
fn a_form_with_a_value_field_is_refused() {
    let env = r#"{"name":"w","launch":{"kind":"command","command":"x","args":[]},"env":[{"key":"K","value":"x"}],"headers":[]}"#;
    assert!(serde_json::from_str::<NewServer>(env).is_err());
    let hdr = r#"{"name":"w","launch":{"kind":"command","command":"x","args":[]},"env":[],"headers":[{"name":"H","var":"V","scheme":"raw","value":"x"}]}"#;
    assert!(serde_json::from_str::<NewServer>(hdr).is_err());
}

#[test]
fn names_and_vars_are_checked() {
    for bad in ["", "-x", "a\u{7}"] {
        assert!(name_is_refused(bad));
        assert_eq!(check(&server(bad, "OK", vec![])), Err(EntryError::NameRefused));
    }
    assert_eq!(check(&server("ok", "OK_1", vec![])), Ok(()));
    for bad in ["1ABC", "A B", ""] {
        assert_eq!(check(&server("ok", bad, vec![])), Err(EntryError::VarRefused));
    }
    let bad_hdr_var = vec![HeaderRef {
        name: "Authorization".into(),
        var: "1ABC".into(),
        scheme: HeaderScheme::Bearer,
    }];
    assert_eq!(check(&server("ok", "OK", bad_hdr_var)), Err(EntryError::VarRefused));
    let hdr = |name: &str, scheme| {
        vec![HeaderRef { name: name.into(), var: "TOKEN".into(), scheme }]
    };
    assert_eq!(
        check(&server("ok", "OK", hdr("X-Api-Key", HeaderScheme::Bearer))),
        Err(EntryError::BearerNotAuthorization)
    );
    assert_eq!(check(&server("ok", "OK", hdr("authorization", HeaderScheme::Bearer))), Ok(()));
    assert_eq!(check(&server("ok", "OK", hdr("X-Api-Key", HeaderScheme::Raw))), Ok(()));
}

#[test]
fn the_url_form_shape_deserialises() {
    let json = r#"{"name":"x","launch":{"kind":"url","url":"https://api.example.com/mcp","transport":"streamable-http"},"env":[],"headers":[{"name":"Authorization","var":"EXAMPLE_TOKEN","scheme":"bearer"}]}"#;
    let got: NewServer = serde_json::from_str(json).unwrap();
    assert_eq!(got, url_server(UrlTransport::StreamableHttp, vec![bearer()]));
}

fn gh(key: &str, var: &str) -> NewServer {
    NewServer {
        name: "gh".into(),
        launch: Launch::Command {
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-github@2025.4.8".into()],
        },
        env: vec![EnvRef { key: key.into(), var: var.into() }],
        headers: vec![],
    }
}

fn url_server(transport: UrlTransport, headers: Vec<HeaderRef>) -> NewServer {
    NewServer {
        name: "x".into(),
        launch: Launch::Url { url: "https://api.example.com/mcp".into(), transport },
        env: vec![],
        headers,
    }
}

fn bearer() -> HeaderRef {
    HeaderRef { name: "Authorization".into(), var: "EXAMPLE_TOKEN".into(), scheme: HeaderScheme::Bearer }
}

fn raw(name: &str, var: &str) -> HeaderRef {
    HeaderRef { name: name.into(), var: var.into(), scheme: HeaderScheme::Raw }
}

#[test]
fn claude_code_and_gemini_and_antigravity_write_braced_references() {
    let want = json!({
        "command": "npx",
        "args": ["-y", "@modelcontextprotocol/server-github@2025.4.8"],
        "env": {"GITHUB_PERSONAL_ACCESS_TOKEN": "${GITHUB_TOKEN}"}
    });
    let s = gh("GITHUB_PERSONAL_ACCESS_TOKEN", "GITHUB_TOKEN");
    for host in ["claude-code", "gemini", "antigravity"] {
        assert_eq!(render(host, &s), Ok(want.clone()), "{host}");
    }
}

#[test]
fn an_empty_env_writes_no_env_key() {
    let mut s = gh("K", "V");
    s.env.clear();
    for host in ["claude-code", "codex"] {
        let v = render(host, &s).unwrap();
        assert!(v.get("env").is_none() && v.get("env_vars").is_none(), "{host}");
    }
}

#[test]
fn codex_passes_a_variable_under_its_own_name() {
    assert_eq!(
        render("codex", &gh("GITHUB_TOKEN", "GITHUB_TOKEN")),
        Ok(json!({
            "command": "npx",
            "args": ["-y", "@modelcontextprotocol/server-github@2025.4.8"],
            "env_vars": ["GITHUB_TOKEN"]
        }))
    );
    assert_eq!(
        render("codex", &gh("GITHUB_PERSONAL_ACCESS_TOKEN", "GITHUB_TOKEN")),
        Err(EntryError::EnvRenameUnsupported)
    );
}

#[test]
fn url_entries() {
    let http = url_server(UrlTransport::StreamableHttp, vec![bearer()]);
    let url = "https://api.example.com/mcp";
    assert_eq!(
        render("claude-code", &http),
        Ok(json!({"type": "http", "url": url, "headers": {"Authorization": "Bearer ${EXAMPLE_TOKEN}"}}))
    );
    assert_eq!(
        render("codex", &http),
        Ok(json!({"url": url, "bearer_token_env_var": "EXAMPLE_TOKEN"}))
    );
    let key = url_server(UrlTransport::StreamableHttp, vec![raw("X-Api-Key", "EXAMPLE_KEY")]);
    assert_eq!(
        render("codex", &key),
        Ok(json!({"url": url, "env_http_headers": {"X-Api-Key": "EXAMPLE_KEY"}}))
    );
    assert_eq!(
        render("claude-code", &key),
        Ok(json!({"type": "http", "url": url, "headers": {"X-Api-Key": "${EXAMPLE_KEY}"}}))
    );
    // A Raw Authorization header is not a Bearer token: it stays an env header.
    let raw_auth = url_server(UrlTransport::StreamableHttp, vec![raw("Authorization", "EXAMPLE_KEY")]);
    assert_eq!(
        render("codex", &raw_auth),
        Ok(json!({"url": url, "env_http_headers": {"Authorization": "EXAMPLE_KEY"}}))
    );
    let sse = url_server(UrlTransport::Sse, vec![]);
    assert_eq!(render("codex", &sse), Err(EntryError::UrlTransportUnsupported));
    assert_eq!(render("claude-code", &sse), Ok(json!({"type": "sse", "url": url})));
    for host in ["gemini", "antigravity"] {
        assert_eq!(render(host, &http), Err(EntryError::UrlUnconfirmed), "{host}");
    }
}

#[test]
fn render_checks_first_and_refuses_other_hosts() {
    assert_eq!(render("cursor", &gh("K", "V")), Err(EntryError::UnsupportedHost));
    assert_eq!(render("claude-code", &gh("K", "1V")), Err(EntryError::VarRefused));
}

#[test]
fn env_on_a_url_server_and_headers_on_a_command_server_are_refused() {
    let mut url = url_server(UrlTransport::StreamableHttp, vec![]);
    url.env = vec![EnvRef { key: "K".into(), var: "V".into() }];
    assert_eq!(check(&url), Err(EntryError::LaunchMismatch));
    assert_eq!(render("claude-code", &url), Err(EntryError::LaunchMismatch));
    let mut cmd = gh("K", "V");
    cmd.env.clear();
    cmd.headers = vec![raw("X-Api-Key", "EXAMPLE_KEY")];
    assert_eq!(check(&cmd), Err(EntryError::LaunchMismatch));
}
