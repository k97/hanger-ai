//! The neutral new-server entry: names only, never a value.

use tauri_app_lib::mcp::switch::entry::{
    check, from_entry, literals_of, name_is_refused, render, EntryError, EnvRef, HeaderRef, HeaderScheme, Launch, NewServer,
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

// --- add and remove an entry in a file's text -------------------------------

use tauri_app_lib::mcp::dialect;
use tauri_app_lib::mcp::registry::{Dialect, ScopeTier};
use tauri_app_lib::mcp::switch::edit::entries::{add_server, entry_of, remove_server, EntryEditError};

fn names(body: &str, d: Dialect) -> Vec<String> {
    let mut v: Vec<String> =
        dialect::parse(body, d, ScopeTier::Global).unwrap().into_iter().map(|s| s.name).collect();
    v.sort();
    v
}

#[test]
fn json_add_then_remove_gives_the_bytes_back() {
    let start = "{\n  // mine\n  \"mcpServers\": {\n    \"a\": { \"command\": \"x\" }\n  }\n}\n";
    let added = add_server(Some(start), Dialect::McpServers, "b", &json!({"command":"y"})).unwrap();
    assert_eq!(names(&added, Dialect::McpServers), vec!["a", "b"]);
    assert!(added.contains("  // mine\n"));
    assert!(added.contains("    \"a\": { \"command\": \"x\" }"));
    assert_eq!(remove_server(&added, Dialect::McpServers, "b").unwrap(), start);
}

#[test]
fn toml_add_then_remove_gives_the_bytes_back() {
    let start = "# keep\n[mcp_servers.a]\ncommand = \"x\"\n";
    let entry = json!({"command":"y","env_vars":["T"],"env_http_headers":{"X-K":"V"}});
    let added = add_server(Some(start), Dialect::CodexToml, "b", &entry).unwrap();
    assert!(added.contains("[mcp_servers.b]"));
    assert!(added.contains("env_vars = [\"T\"]"));
    assert_eq!(names(&added, Dialect::CodexToml), vec!["a", "b"]);
    assert_eq!(entry_of(&added, Dialect::CodexToml, "b").unwrap()["env_http_headers"]["X-K"], "V");
    assert_eq!(remove_server(&added, Dialect::CodexToml, "b").unwrap(), start);
}

#[test]
fn adding_to_no_file_creates_it() {
    let made = add_server(None, Dialect::McpServers, "b", &json!({"command":"y"})).unwrap();
    assert_eq!(names(&made, Dialect::McpServers), vec!["b"]);
    let toml = add_server(None, Dialect::CodexToml, "b", &json!({"command":"x"})).unwrap();
    assert_eq!(toml, "[mcp_servers.b]\ncommand = \"x\"\n");
}

#[test]
fn adding_a_declared_name_is_refused_in_either_spelling() {
    let e = json!({"command":"y"});
    let legacy = "[tools.a]\ncommand = \"x\"\n";
    assert_eq!(add_server(Some(legacy), Dialect::CodexToml, "a", &e), Err(EntryEditError::AlreadyThere));
    let j = "{\"mcpServers\":{\"a\":{\"command\":\"x\"}}}";
    assert_eq!(add_server(Some(j), Dialect::McpServers, "a", &e), Err(EntryEditError::AlreadyThere));
}

#[test]
fn remove_takes_out_every_declaration_of_the_name() {
    let toml = "[mcp_servers.a]\ncommand = \"x\"\n\n[tools.a]\ncommand = \"z\"\n\n[mcp_servers.k]\ncommand = \"q\"\n";
    let got = remove_server(toml, Dialect::CodexToml, "a").unwrap();
    assert_eq!(names(&got, Dialect::CodexToml), vec!["k"]);
    let j = "{\"mcpServers\":{\"a\":{\"command\":\"x\"},\"k\":{\"command\":\"q\"},\"a\":{\"command\":\"z\"}}}";
    let got = remove_server(j, Dialect::McpServers, "a").unwrap();
    assert_eq!(names(&got, Dialect::McpServers), vec!["k"]);
}

#[test]
fn remove_of_an_absent_name_is_not_found() {
    let j = "{\"mcpServers\":{\"a\":{\"command\":\"x\"}}}";
    assert_eq!(remove_server(j, Dialect::McpServers, "z"), Err(EntryEditError::NotFound));
    assert_eq!(remove_server("{}", Dialect::McpServers, "z"), Err(EntryEditError::NotFound));
    assert_eq!(remove_server("[mcp_servers.a]\n", Dialect::CodexToml, "z"), Err(EntryEditError::NotFound));
}

#[test]
fn claude_json_is_unsupported() {
    let e = json!({"command":"y"});
    for d in [Dialect::ClaudeJson, Dialect::ClaudeAiConnectors, Dialect::Unsupported] {
        assert_eq!(add_server(Some("{}"), d, "b", &e), Err(EntryEditError::UnsupportedDialect));
        assert_eq!(remove_server("{}", d, "b"), Err(EntryEditError::UnsupportedDialect));
        assert_eq!(entry_of("{}", d, "b"), Err(EntryEditError::UnsupportedDialect));
    }
}

#[test]
fn entry_of_returns_the_parsed_entry() {
    let j = "{\"mcpServers\":{\"a\":{\"command\":\"x\",\"args\":[\"1\"]}}}";
    assert_eq!(entry_of(j, Dialect::McpServers, "a").unwrap(), json!({"command":"x","args":["1"]}));
    assert_eq!(entry_of(j, Dialect::McpServers, "q"), Err(EntryEditError::NotFound));
    let t = "[mcp_servers.a]\ncommand = \"x\"\n";
    assert_eq!(entry_of(t, Dialect::CodexToml, "a").unwrap(), json!({"command":"x"}));
}

#[test]
fn a_map_key_that_is_missing_is_created() {
    let got = add_server(Some("{\"other\": 1}\n"), Dialect::McpServers, "b", &json!({"command":"y"})).unwrap();
    assert_eq!(names(&got, Dialect::McpServers), vec!["b"]);
    assert!(got.contains("\"other\": 1"));
}

fn ghp() -> String {
    format!("ghp_{}", "a".repeat(36))
}
fn sk() -> String {
    format!("sk-{}", "a".repeat(40))
}

#[test]
fn from_entry_keeps_references() {
    let e = json!({"command":"npx","args":["-y","p@1.0.0"],"env":{"K":"${V}","L":"$W"}});
    let got = from_entry(&e, Dialect::McpServers, "gemini").unwrap();
    assert_eq!(got.name, "");
    assert_eq!(got.env, vec![EnvRef { key: "K".into(), var: "V".into() }, EnvRef { key: "L".into(), var: "W".into() }]);
    assert_eq!(got.launch, Launch::Command { command: "npx".into(), args: vec!["-y".into(), "p@1.0.0".into()] });
}

#[test]
fn from_entry_reads_codex_references() {
    let e = json!({"url":"https://x.example/mcp","bearer_token_env_var":"B","env_http_headers":{"X-Id":"I"},"env_vars":["T"]});
    let got = from_entry(&e, Dialect::CodexToml, "codex").unwrap();
    assert_eq!(got.env, vec![EnvRef { key: "T".into(), var: "T".into() }]);
    assert_eq!(
        got.headers,
        vec![
            HeaderRef { name: "Authorization".into(), var: "B".into(), scheme: HeaderScheme::Bearer },
            HeaderRef { name: "X-Id".into(), var: "I".into(), scheme: HeaderScheme::Raw },
        ]
    );
    assert_eq!(got.launch, Launch::Url { url: "https://x.example/mcp".into(), transport: UrlTransport::StreamableHttp });
}

#[test]
fn from_entry_reads_json_headers() {
    let e = json!({"type":"sse","url":"https://x.example/mcp","headers":{
        "authorization":"bearer ${T}","X-Key":"${K}","X-Other":"Bearer ${Z}","X-Lit":"abc"}});
    let got = from_entry(&e, Dialect::McpServers, "claude-code").unwrap();
    assert_eq!(got.launch, Launch::Url { url: "https://x.example/mcp".into(), transport: UrlTransport::Sse });
    assert_eq!(got.headers.len(), 2);
    assert!(got.headers.contains(&HeaderRef { name: "authorization".into(), var: "T".into(), scheme: HeaderScheme::Bearer }));
    assert!(got.headers.contains(&HeaderRef { name: "X-Key".into(), var: "K".into(), scheme: HeaderScheme::Raw }));
    let lits = literals_of(&e, Dialect::McpServers, "claude-code").unwrap();
    let mut names: Vec<&str> = lits.headers.iter().map(|(n, _)| n.as_str()).collect();
    names.sort();
    assert_eq!(names, vec!["X-Lit", "X-Other"]); // Bearer off Authorization, and a plain literal
}

#[test]
fn a_literal_is_left_out_of_the_new_server() {
    let e = json!({"command":"x","env":{"LOG_LEVEL":"debug"}});
    let got = from_entry(&e, Dialect::McpServers, "claude-code").unwrap();
    assert!(got.env.is_empty());
    assert!(!serde_json::to_string(&got).unwrap().contains("debug"));
    assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap().env, vec![("LOG_LEVEL".to_string(), "debug".to_string())]);
}

#[test]
fn a_codex_env_table_is_literal() {
    let e = json!({"command":"x","env":{"K":"${V}"}});
    assert!(from_entry(&e, Dialect::CodexToml, "codex").unwrap().env.is_empty());
    assert_eq!(literals_of(&e, Dialect::CodexToml, "codex").unwrap().env.len(), 1);
}

#[test]
fn a_secret_looking_argument_is_refused() {
    for args in [json!(["--api-key", sk()]), json!(["--key", ghp()]), json!(["--token", "abcdefgh"])] {
        let e = json!({"command":"x","args":args});
        assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
        assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
    }
}

#[test]
fn a_secret_in_a_url_is_refused() {
    let e = json!({"url": format!("https://x.example/mcp?api_key={}", sk())});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
    let e = json!({"url": format!("https://x.example/mcp?t={}", ghp())});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
    let e = json!({"url":"https://user:pass@x.example/mcp"});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::UrlHasCredentials);
}

#[test]
fn a_literal_the_detector_flags_is_refused() {
    let e = json!({"command":"x","env":{"GITHUB_TOKEN": ghp()}});
    assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
    assert!(!serde_json::to_string(&from_entry(&e, Dialect::McpServers, "claude-code").unwrap()).unwrap().contains("ghp_"));
}

#[test]
fn other_dialects_and_empty_entries_are_refused() {
    let e = json!({"command":"x"});
    assert_eq!(from_entry(&e, Dialect::VsCodeServers, "vscode").unwrap_err(), EntryError::UnsupportedHost);
    assert_eq!(literals_of(&e, Dialect::ZedContextServers, "zed").unwrap_err(), EntryError::UnsupportedHost);
    assert_eq!(from_entry(&json!({"env":{}}), Dialect::McpServers, "claude-code").unwrap_err(), EntryError::LaunchMismatch);
}

#[test]
fn near_miss_references_are_literals() {
    let e = json!({"command":"x","env":{"A":"token ${V}","B":"${V:-x}"},"headers":{}});
    assert!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap().env.is_empty());
    assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap().env.len(), 2);
    let e = json!({"url":"https://x.example/mcp","headers":{"X-Custom":"token ${V}"}});
    assert!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap().headers.is_empty());
    assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap().headers.len(), 1);
}

#[test]
fn a_codex_http_headers_literal_is_held_back() {
    let e = json!({"url":"https://x.example/mcp","http_headers":{"X-Region":"eu"}});
    assert!(from_entry(&e, Dialect::CodexToml, "codex").unwrap().headers.is_empty());
    assert_eq!(literals_of(&e, Dialect::CodexToml, "codex").unwrap().headers, vec![("X-Region".to_string(), "eu".to_string())]);
}

#[test]
fn a_value_hanger_cannot_read_whole_is_refused() {
    for e in [
        json!({"command":"x","args":["--port", 8080]}),
        json!({"command":"x","args":"nope"}),
        json!({"command":"x","url":5}),
        json!({"url":"https://x.example/mcp","command":5}),
        json!({"command":"x","env":{"A":null}}),
        json!({"command":"x","env":{"A":["b"]}}),
        json!({"url":"not a url"}),
        json!({"url":"http://["}),
    ] {
        assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::LaunchMismatch, "{e}");
    }
}

#[test]
fn a_number_or_bool_env_value_is_a_literal_as_json_text() {
    let e = json!({"command":"x","env":{"PORT":8080,"DEBUG":true}});
    assert!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap().env.is_empty());
    let mut got = literals_of(&e, Dialect::McpServers, "claude-code").unwrap().env;
    got.sort(); // serde_json's map is key-ordered here, not source-ordered
    assert_eq!(got, vec![("DEBUG".to_string(), "true".to_string()), ("PORT".to_string(), "8080".to_string())]);
}

#[test]
fn a_codex_entry_is_read_as_strictly_as_a_json_one() {
    for e in [
        json!({"command":"x","env_vars":["A", 5]}),
        json!({"command":"x","env_vars":"A"}),
        json!({"url":"https://x.example/mcp","bearer_token_env_var":5}),
        json!({"command":"x","env":"A=1"}),
        json!({"url":"https://x.example/mcp","http_headers":["a"]}),
        json!({"url":"https://x.example/mcp","env_http_headers":["a"]}),
        json!({"url":"https://x.example/mcp","env_http_headers":{"X":5}}),
    ] {
        assert_eq!(from_entry(&e, Dialect::CodexToml, "codex").unwrap_err(), EntryError::LaunchMismatch, "{e}");
    }
    let e = json!({"command":"x","headers":"nope"});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::LaunchMismatch);
}

#[test]
fn a_codex_variable_that_is_not_a_name_is_refused() {
    for e in [
        json!({"command":"x","env_vars":["1BAD"]}),
        json!({"url":"https://x.example/mcp","bearer_token_env_var":"a b"}),
        json!({"url":"https://x.example/mcp","env_http_headers":{"X":"a-b"}}),
    ] {
        assert_eq!(from_entry(&e, Dialect::CodexToml, "codex").unwrap_err(), EntryError::VarRefused, "{e}");
    }
}

#[test]
fn a_number_under_a_secret_looking_key_is_flagged() {
    let e = json!({"command":"x","env":{"API_KEY":123456789}});
    assert!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap().env.is_empty());
    assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
}

#[test]
fn a_body_of_only_whitespace_is_no_file() {
    let json = add_server(Some("  \n"), Dialect::McpServers, "b", &json!({"command":"y"})).unwrap();
    assert_eq!(names(&json, Dialect::McpServers), vec!["b"]);
    let toml = add_server(Some("\n\n"), Dialect::CodexToml, "b", &json!({"command":"x"})).unwrap();
    assert_eq!(names(&toml, Dialect::CodexToml), vec!["b"]);
}

fn runtime() -> String {
    format!("rt-{}", "Zq8w".repeat(4))
}

#[test]
fn a_copy_source_with_a_credential_in_a_query_or_a_header_argument_is_refused() {
    let e = json!({"url": format!("https://x.example/mcp?key={}", runtime())});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
    let e = json!({"url": "https://x.example/mcp?region=eu"});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::UrlHasQuery);
    let e = json!({"command":"x","args":["--header", format!("Authorization: Bearer {}", runtime())]});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
}

#[test]
fn a_bearer_literal_header_is_not_copied_by_anyone() {
    let e = json!({"url":"https://x.example/mcp","headers":{"Authorization": format!("Bearer {}", runtime())}});
    assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::SecretInEntry);
    // A reference is not a literal.
    let e = json!({"url":"https://x.example/mcp","headers":{"Authorization":"Bearer ${EXAMPLE_TOKEN}"}});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap().headers.len(), 1);
}

// A variable name is not a secret, but a spelling shaped like a credential is one that was pasted.
// `AKIA` and sixteen upper-case characters is a legal identifier, and so is `ghp_` and 24 letters.
fn token_shaped_names() -> Vec<String> {
    // AWS's documented example, then a name built at run time so no token-looking literal sits in the source.
    vec!["AKIAIOSFODNN7EXAMPLE".to_string(), format!("ghp_{}", "a".repeat(24))]
}

#[test]
fn a_form_variable_shaped_like_a_token_is_refused() {
    for name in token_shaped_names() {
        assert_eq!(check(&server("ok", &name, vec![])), Err(EntryError::SecretInEntry), "env {name}");
        for scheme in [HeaderScheme::Raw, HeaderScheme::Bearer] {
            let h = vec![HeaderRef { name: "Authorization".into(), var: name.clone(), scheme }];
            assert_eq!(check(&server("ok", "OK", h)), Err(EntryError::SecretInEntry), "header {name}");
        }
    }
    // The spelling rule still answers first, and an ordinary name still passes.
    assert_eq!(check(&server("ok", "1ABC", vec![])), Err(EntryError::VarRefused));
    assert_eq!(check(&server("ok", "GITHUB_TOKEN", vec![])), Ok(()));
}

#[test]
fn a_codex_variable_shaped_like_a_token_is_refused_on_the_copy() {
    for name in token_shaped_names() {
        for e in [
            json!({"command":"x","env_vars":[name]}),
            json!({"url":"https://x.example/mcp","bearer_token_env_var":name}),
            json!({"url":"https://x.example/mcp","env_http_headers":{"X-Key":name}}),
        ] {
            assert_eq!(from_entry(&e, Dialect::CodexToml, "codex").unwrap_err(), EntryError::SecretInEntry, "{e}");
            assert_eq!(literals_of(&e, Dialect::CodexToml, "codex").unwrap_err(), EntryError::SecretInEntry, "{e}");
        }
    }
    let e = json!({"command":"x","env_vars":["GITHUB_TOKEN"]});
    assert_eq!(from_entry(&e, Dialect::CodexToml, "codex").unwrap().env.len(), 1);
}

#[test]
fn an_input_reference_is_refused_in_any_value_a_copy_would_carry() {
    for e in [
        json!({"command":"x","env":{"K":"${input:k}"}}),
        json!({"command":"x","env":{"K":"${input:}"}}),
        json!({"url":"https://x.example/mcp","headers":{"Authorization":"Bearer ${input:t}"}}),
        json!({"command":"x","args":["--dir","${input:dir}"]}),
        json!({"url":"https://x.example/${input:path}"}),
    ] {
        assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::InputReference, "{e}");
        assert_eq!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::InputReference, "{e}");
    }
    // An env reference is a reference to its name.
    let e = json!({"command":"x","env":{"K":"${env:V}"}});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap().env, vec![EnvRef { key: "K".into(), var: "V".into() }]);
    assert!(literals_of(&e, Dialect::McpServers, "claude-code").unwrap().env.is_empty());
}

#[test]
fn a_shell_default_on_a_variable_named_input_is_not_an_input_reference() {
    let e = json!({"command":"bash","args":["-c","echo ${input:-x} ${input:+y} ${input:=z} ${input:?w}"]});
    assert!(from_entry(&e, Dialect::McpServers, "claude-code").is_ok());
    assert!(literals_of(&e, Dialect::McpServers, "claude-code").is_ok());
    // A real reference anywhere in the same value is still refused.
    let e = json!({"command":"bash","args":["-c","echo ${input:-x} ${input:t}"]});
    assert_eq!(from_entry(&e, Dialect::McpServers, "claude-code").unwrap_err(), EntryError::InputReference);
}
