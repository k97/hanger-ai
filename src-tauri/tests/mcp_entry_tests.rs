//! The neutral new-server entry: names only, never a value.

use tauri_app_lib::mcp::switch::entry::{
    add_name_refused, check, check_fields, from_entry, refuse_launch, literals_of, name_is_refused, normalise_name, render, EntryError, EnvRef, HeaderRef,
    HeaderScheme, Launch, NewServer, UrlTransport, NAME_RULE,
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

// --- A1.0: `check` reads every key, name, URL and size (rulings 1 to 3) --------

fn with_name(mut s: NewServer, name: &str) -> NewServer {
    s.name = name.into();
    s
}

#[test]
fn an_env_key_is_judged_as_a_variable_spelling_and_for_a_credential_shape() {
    // The token is the key; `var` is clean, as it is after "Use a different shell variable".
    assert_eq!(check(&gh(&ghp(), "MY_TOKEN")), Err(EntryError::SecretInEntry));
    assert_eq!(check(&gh(&sk(), "MY_TOKEN")), Err(EntryError::SecretInEntry));
    for bad in ["", "1ABC", "A B", "A-B", "A.B", "A\u{202e}B"] {
        assert_eq!(check(&gh(bad, "MY_TOKEN")), Err(EntryError::KeyRefused), "key {bad:?}");
    }
    assert_eq!(check(&gh("GITHUB_PERSONAL_ACCESS_TOKEN", "MY_TOKEN")), Ok(()));
}

#[test]
fn a_header_name_is_judged_as_a_header_name_and_for_a_credential_shape() {
    let named = |name: &str| url_server(UrlTransport::StreamableHttp, vec![raw(name, "MY_TOKEN")]);
    assert_eq!(check(&named(&ghp())), Err(EntryError::SecretInEntry));
    for bad in ["", "a b", "-x", "X_Key", "X:Key", "X-Key\n", "X\u{200b}Key"] {
        assert_eq!(check(&named(bad)), Err(EntryError::KeyRefused), "header {bad:?}");
    }
    for ok in ["Authorization", "X-Api-Key", "X-Id", "x-key"] {
        assert_eq!(check(&named(ok)), Ok(()), "header {ok:?}");
    }
}

#[test]
fn a_name_is_judged_by_the_strict_rule_on_every_path() {
    for bad in ["Context 7", "GitHub", "a/b", "a.b", "..", "../../x", "constructor", "prototype", "__proto__", "a\u{202e}b", "a\u{200b}b", "_x"] {
        assert_eq!(check(&with_name(gh("K", "V"), bad)), Err(EntryError::NameRefused), "name {bad:?}");
    }
    for ok in ["a", "context7", "my_server-2", "0day", &"a".repeat(64)] {
        assert_eq!(check(&with_name(gh("K", "V"), ok)), Ok(()), "name {ok:?}");
    }
}

#[test]
fn the_name_vectors_hold_for_the_rule_and_the_suggester() {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/name_vectors.json")).expect("name_vectors.json is JSON");
    let cases = file["cases"].as_array().expect("cases");
    assert!(cases.len() >= 35, "the vector file must not be emptied");
    // The rule is also stated as a pattern; the function and the pattern agree on every vector.
    let pattern = regex::Regex::new(&format!("^{NAME_RULE}$")).unwrap();
    for case in cases {
        let raw = case["raw"].as_str().unwrap();
        let valid = case["valid"].as_bool().unwrap();
        assert_eq!(!add_name_refused(raw), valid, "valid? {raw:?}");
        let by_pattern = pattern.is_match(raw) && raw != "constructor" && raw != "prototype";
        assert_eq!(by_pattern, valid, "pattern on {raw:?}");
        let suggested = normalise_name(raw);
        assert_eq!(suggested.as_deref(), case["suggested"].as_str(), "suggestion for {raw:?}");
        if let Some(s) = suggested {
            assert!(!add_name_refused(&s), "a suggestion must be acceptable: {s:?}");
        }
    }
}

#[test]
fn every_field_has_a_cap_and_a_refusal_that_says_so() {
    let big = |n: usize| "x".repeat(n);
    let cmd = |c: String, args: Vec<String>| NewServer { launch: Launch::Command { command: c, args }, ..gh("K", "V") };
    // A 10 MB command: refused, and refused by size, not by anything it contains.
    assert_eq!(check(&cmd(big(10 * 1024 * 1024), vec![])), Err(EntryError::InputTooLarge));
    assert_eq!(check(&cmd(big(4097), vec![])), Err(EntryError::InputTooLarge));
    assert_eq!(check(&cmd("npx".into(), vec![big(4097)])), Err(EntryError::InputTooLarge));
    assert_eq!(check(&cmd("npx".into(), vec!["a".into(); 257])), Err(EntryError::InputTooLarge));
    assert_eq!(check(&cmd(big(4096), vec![big(4096)])), Ok(()));
    assert_eq!(check(&with_name(gh("K", "V"), &"a".repeat(65))), Err(EntryError::InputTooLarge));
    let url = |u: String| NewServer {
        launch: Launch::Url { url: u, transport: UrlTransport::StreamableHttp },
        env: vec![],
        ..gh("K", "V")
    };
    assert_eq!(check(&url(format!("https://a.example/{}", big(2100)))), Err(EntryError::InputTooLarge));
    let mut long_var = gh("K", "V");
    long_var.env = vec![EnvRef { key: "K".into(), var: big(129) }];
    assert_eq!(check(&long_var), Err(EntryError::InputTooLarge));
    long_var.env = vec![EnvRef { key: big(129), var: "V".into() }];
    assert_eq!(check(&long_var), Err(EntryError::InputTooLarge));
    let mut many = gh("K", "V");
    many.env = (0..65).map(|i| EnvRef { key: format!("K{i}"), var: format!("V{i}") }).collect();
    assert_eq!(check(&many), Err(EntryError::InputTooLarge));
    let mut headers = url_server(UrlTransport::StreamableHttp, vec![]);
    headers.headers = (0..33).map(|i| raw(&format!("X-H{i}"), &format!("V{i}"))).collect();
    assert_eq!(check(&headers), Err(EntryError::InputTooLarge));
    // Each argument is within its cap and the whole entry is not: 256 x 4096 bytes is a megabyte.
    assert_eq!(check(&cmd("npx".into(), vec![big(4096); 256])), Err(EntryError::InputTooLarge));
}

#[test]
fn a_url_is_http_or_https_and_nothing_else() {
    let url = |u: &str| NewServer {
        launch: Launch::Url { url: u.into(), transport: UrlTransport::StreamableHttp },
        env: vec![],
        ..gh("K", "V")
    };
    for bad in ["ws://h.example/mcp", "wss://h.example/mcp", "javascript:alert(1)", "file:///etc/passwd", "data:text/plain,x", "ftp://h.example/x", "not a url", ""] {
        assert_eq!(check(&url(bad)), Err(EntryError::LaunchMismatch), "{bad:?}");
    }
    for ok in ["http://localhost:8080/mcp", "https://h.example/mcp"] {
        assert_eq!(check(&url(ok)), Ok(()), "{ok:?}");
    }
}

// --- A1.0, end to end: what `check` lets through is written -------------------

use std::fs;
use std::path::PathBuf;
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchFailure, SwitchPlaces};
use tauri_app_lib::mcp::switch::project::KnownProject;

/// `engine_base` reads these two from the process environment, which every test in this file shares and
/// which a session running inside Claude Code has set. Held for a whole test.
static ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    places: SwitchPlaces,
}

fn bench() -> Bench {
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::remove_var("CODEX_HOME");
    let dir = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(dir.path()).expect("real temp dir");
    for sub in ["home", "system", "repo"] {
        fs::create_dir_all(root.join(sub)).unwrap();
    }
    let places = SwitchPlaces {
        home: root.join("home"),
        system: root.join("system"),
        backups: root.join("data").join("switch").join("backups"),
        stash: root.join("data").join("switch").join("stash"),
        commands: root.join("data").join("commands"),
        data_dir: root.join("data"),
    };
    Bench { _dir: dir, root, places }
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() }
}

#[tokio::test]
async fn a_token_shaped_env_key_is_not_written_into_a_repository_file() {
    let _turn = ENV.lock().await;
    let b = bench();
    let repo = b.root.join("repo");
    fs::create_dir_all(b.places.home.join(".gemini")).unwrap();
    fs::write(
        b.places.home.join(".gemini/trustedFolders.json"),
        json!({ repo.to_string_lossy(): "TRUST_FOLDER" }).to_string(),
    )
    .unwrap();
    let spelled = repo.to_string_lossy().into_owned();
    let project = KnownProject::among(&spelled, std::slice::from_ref(&spelled)).expect("a known root");
    // Gemini's repository row takes variables. The key is the token; `var` is clean.
    let got = ops::add_at(&b.places, &no_cli(), "gemini", Some(&project), gh(&ghp(), "MY_TOKEN"), |_| None).await;
    assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry));
    let file = repo.join(".gemini/settings.json");
    let on_disk = fs::read_to_string(&file).unwrap_or_default();
    assert!(!on_disk.contains(&ghp()), "the token reached the repository file");
}

#[tokio::test]
async fn a_token_shaped_header_name_is_not_written_into_codex_config() {
    let _turn = ENV.lock().await;
    let b = bench();
    fs::create_dir_all(b.places.home.join(".codex")).unwrap();
    // Codex's global row takes URLs and headers; `env_http_headers` writes the header name as given.
    let server = url_server(UrlTransport::StreamableHttp, vec![raw(&ghp(), "MY_TOKEN")]);
    let got = ops::add_for(&b.places, &no_cli(), "codex", server, |_| None).await;
    assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry));
    let on_disk = fs::read_to_string(b.places.home.join(".codex/config.toml")).unwrap_or_default();
    assert!(!on_disk.contains(&ghp()), "the token reached the Codex config");
}

#[tokio::test]
async fn a_name_that_breaks_the_rule_is_not_added_to_a_file_engine() {
    let _turn = ENV.lock().await;
    let b = bench();
    fs::create_dir_all(b.places.home.join(".codex")).unwrap();
    for bad in ["Context 7", "a/b", "constructor", "a\u{202e}b"] {
        let got = ops::add_for(&b.places, &no_cli(), "codex", with_name(gh("K", "K"), bad), |_| None).await;
        assert_eq!(got.err(), Some(SwitchFailure::NameRefused), "{bad:?}");
    }
    assert!(!b.places.home.join(".codex/config.toml").exists());
}

/// A copy's literal env keys and header names are carried by `merge_literals` after `render`, so
/// `check` never sees them. Probed 2026-12-01: a token-shaped key with a harmless value passed
/// `literals_of`. It is refused now, as a token-shaped key is anywhere else.
#[test]
fn a_copy_source_whose_literal_key_is_shaped_like_a_credential_is_refused() {
    let env = json!({"command": "x", "env": {ghp(): "harmless"}});
    assert_eq!(literals_of(&env, Dialect::McpServers, "claude-code").err(), Some(EntryError::SecretInEntry));
    let headers = json!({"url": "https://a.example/mcp", "type": "http", "headers": {ghp(): "harmless"}});
    assert_eq!(literals_of(&headers, Dialect::McpServers, "claude-code").err(), Some(EntryError::SecretInEntry));
    let toml = json!({"url": "https://a.example/mcp", "http_headers": {sk(): "harmless"}});
    assert_eq!(literals_of(&toml, Dialect::CodexToml, "codex").err(), Some(EntryError::SecretInEntry));
}

// --- A1.3: every refusal, on the field that caused it ---------------------------------------------

fn fields(server: &NewServer) -> Vec<(String, EntryError)> {
    check_fields(server).into_iter().map(|p| (p.field, p.error)).collect()
}

fn pair(field: &str, error: EntryError) -> (String, EntryError) {
    (field.to_string(), error)
}

#[test]
fn each_refusal_is_named_on_its_field_in_checks_order() {
    let mut s = with_name(gh("", "1BAD"), "Context 7");
    s.env.push(EnvRef { key: ghp(), var: "OK_VAR".into() });
    s.env.push(EnvRef { key: "FINE".into(), var: "FINE".into() });
    assert_eq!(
        fields(&s),
        [
            pair("name", EntryError::NameRefused),
            pair("env.0.key", EntryError::KeyRefused),
            pair("env.0.var", EntryError::VarRefused),
            pair("env.1.key", EntryError::SecretInEntry),
        ]
    );
    // A URL server with an env entry, a bad header name and Bearer on another header.
    let mut u = url_server(UrlTransport::StreamableHttp, vec![raw("X_Key", "V"), HeaderRef { name: "X-Api-Key".into(), var: "V".into(), scheme: HeaderScheme::Bearer }]);
    u.env.push(EnvRef { key: "K".into(), var: "V".into() });
    assert_eq!(
        fields(&u),
        [
            pair("header.0.name", EntryError::KeyRefused),
            pair("header.1.name", EntryError::BearerNotAuthorization),
            pair("launch", EntryError::LaunchMismatch),
        ]
    );
    // A URL with a scheme that is not http is a problem of the launch.
    let ws = NewServer { launch: Launch::Url { url: "ws://h.example/mcp".into(), transport: UrlTransport::StreamableHttp }, env: vec![], ..gh("K", "V") };
    assert_eq!(fields(&ws), [pair("launch", EntryError::LaunchMismatch)]);
    assert_eq!(fields(&gh("K", "V")), []);
}

#[test]
fn a_cap_is_named_on_its_field_and_nothing_else_is_read() {
    let big = |n: usize| "x".repeat(n);
    // Over its cap, a field is the only thing said: no regex ran on it, or on a name that is also bad.
    let long = NewServer { launch: Launch::Command { command: big(10 * 1024 * 1024), args: vec![] }, ..with_name(gh("K", "V"), "Context 7") };
    assert_eq!(fields(&long), [pair("launch", EntryError::InputTooLarge)]);
    assert_eq!(fields(&with_name(gh("K", "V"), &big(65))), [pair("name", EntryError::InputTooLarge)]);
    let mut var = gh("K", "V");
    var.env = vec![EnvRef { key: "K".into(), var: big(129) }];
    assert_eq!(fields(&var), [pair("env.0.var", EntryError::InputTooLarge)]);
    let mut many = gh("K", "V");
    many.env = (0..65).map(|i| EnvRef { key: format!("K{i}"), var: format!("V{i}") }).collect();
    assert_eq!(fields(&many), [pair("env", EntryError::InputTooLarge)]);
    let mut headers = url_server(UrlTransport::StreamableHttp, vec![]);
    headers.headers = (0..33).map(|i| raw(&format!("X-H{i}"), &format!("V{i}"))).collect();
    assert_eq!(fields(&headers), [pair("headers", EntryError::InputTooLarge)]);
}

/// `check` is the first of `check_fields`, so the two cannot answer differently.
#[test]
fn check_is_the_first_field_problem() {
    let mut mixed = with_name(gh("", "1BAD"), "Context 7");
    mixed.env.push(EnvRef { key: ghp(), var: "OK_VAR".into() });
    let servers = [
        gh("K", "V"),
        mixed,
        with_name(gh("K", "V"), "constructor"),
        url_server(UrlTransport::Sse, vec![bearer()]),
        url_server(UrlTransport::StreamableHttp, vec![raw("X_Key", "V")]),
        NewServer { launch: Launch::Command { command: "x".repeat(5000), args: vec![] }, ..gh("K", "V") },
    ];
    for s in servers {
        let first = check_fields(&s).into_iter().next();
        assert_eq!(check(&s), first.map_or(Ok(()), |p| Err(p.error)), "{}", s.name);
    }
}

/// A header with two things wrong is one problem, on its field: the first of them.
#[test]
fn a_field_is_named_once() {
    let both = url_server(UrlTransport::StreamableHttp, vec![HeaderRef { name: "X_Key".into(), var: "V".into(), scheme: HeaderScheme::Bearer }]);
    assert_eq!(fields(&both), [pair("header.0.name", EntryError::KeyRefused)]);
}

/// `launch_is_secret` read `-e NAME=value` as a flag `-e`, which names no secret, so a plain value after it
/// passed and only a credential-shaped one was caught (the pinned answer, until review finding 1 of
/// 2026-12-01). A literal env value never crosses, whatever its shape, so docker's `-e` and `--env` take a
/// name or a reference and nothing else.
#[test]
fn a_docker_env_flag_with_a_literal_value_is_refused() {
    let run = |flag: &[&str]| {
        let mut args = vec!["run".to_string(), "-i".to_string(), "--rm".to_string()];
        args.extend(flag.iter().map(|s| s.to_string()));
        args.push("ghcr.io/x/y:1".to_string());
        args
    };
    for command in ["docker", "podman", "/usr/local/bin/docker"] {
        for flag in [
            vec!["-e", "GITHUB_TOKEN=abc123"],
            vec!["--env", "GITHUB_TOKEN=abc123"],
            vec!["--env=GITHUB_TOKEN=abc123"],
            vec!["-eGITHUB_TOKEN=abc123"],
            vec!["-e", "LOG_LEVEL=debug"],
        ] {
            assert_eq!(refuse_launch(command, &run(&flag), None), Err(EntryError::SecretInEntry), "{command} {flag:?}");
        }
    }
    let token = format!("GITHUB_TOKEN={}", ghp());
    assert_eq!(refuse_launch("docker", &run(&["-e", &token]), None), Err(EntryError::SecretInEntry));
    // A name alone, a reference and an empty value carry no value. (`--env=GITHUB_TOKEN` is refused by
    // `redact_launch`, which reads a secret word in any `--flag=word`; a different, older rule.)
    for flag in [vec!["-e", "GITHUB_TOKEN"], vec!["-e", "GITHUB_TOKEN=${MY_TOKEN}"], vec!["--env=LOG_LEVEL"], vec!["-e", "A="]] {
        assert_eq!(refuse_launch("docker", &run(&flag), None), Ok(()), "{flag:?}");
    }
    // The rule does not find the image, so a flag after it is read too: the rare false refusal it accepts
    // (re-check R1; the table of layouts is docker_env_cases.json).
    let after = ["run", "ghcr.io/x/y:1", "-e", "K=v"].map(String::from);
    assert_eq!(refuse_launch("docker", &after, None), Err(EntryError::SecretInEntry));
    // `-e` means something else to other commands: node's is a script.
    assert_eq!(refuse_launch("node", &["-e".to_string(), "x=1".to_string()], None), Ok(()));
}

/// The name rule is an ASCII class, and `ghp_` and 24 lowercase letters is inside it, so a name can be a
/// credential. It is judged as one on the field `name` (review finding 2, 2026-12-01).
#[test]
fn a_name_shaped_like_a_credential_is_refused_though_the_rule_allows_it() {
    let github_pat = format!("github_pat_{}", "a".repeat(24));
    let glpat = format!("glpat-{}", "a".repeat(12));
    for name in [ghp(), sk().to_lowercase(), github_pat, glpat] {
        assert!(!add_name_refused(&name), "the rule itself accepts {name:?}: this is the gap");
        assert_eq!(check(&with_name(gh("K", "V"), &name)), Err(EntryError::SecretInEntry), "{name:?}");
        assert_eq!(fields(&with_name(gh("K", "V"), &name)), [pair("name", EntryError::SecretInEntry)], "{name:?}");
    }
    // An ordinary name that merely contains the letters is fine.
    assert_eq!(check(&with_name(gh("K", "V"), "ghp-notes")), Ok(()));
}

/// Review findings 5 and 6: `${input:id}` and an empty command were refused by the TypeScript reader only,
/// so an entry edited in the card after the read, or sent by anything else, reached the writer.
#[test]
fn an_input_reference_and_an_empty_command_are_refused_on_the_launch() {
    let cmd = |command: &str, args: &[&str]| NewServer {
        launch: Launch::Command { command: command.into(), args: args.iter().map(|a| a.to_string()).collect() },
        ..gh("K", "V")
    };
    let url = |u: &str| NewServer { launch: Launch::Url { url: u.into(), transport: UrlTransport::StreamableHttp }, env: vec![], ..gh("K", "V") };
    for bad in [
        cmd("npx", &["-y", "${input:token}"]),
        cmd("${input:bin}", &[]),
        cmd("npx", &["--key=${input:k}x"]),
        url("https://a.example/${input:path}"),
    ] {
        assert_eq!(fields(&bad), [pair("launch", EntryError::InputReference)], "{bad:?}");
        assert_eq!(check(&bad), Err(EntryError::InputReference));
    }
    for empty in ["", "  ", "\t"] {
        assert_eq!(fields(&cmd(empty, &["-y"])), [pair("launch", EntryError::LaunchMismatch)], "{empty:?}");
    }
    // A shell default on a variable that is named input is not a reference (the existing rule).
    assert_eq!(fields(&cmd("npx", &["${input:-x}"])), []);
    assert_eq!(fields(&cmd("npx", &["-y", "x"])), []);
}

/// A4 disagreement 3: what counts as a variable reference in a command or an argument, which two of the
/// engines (Claude Code for `${NAME}`, Gemini for both) replace themselves when they start the server.
#[test]
fn launch_refs_finds_a_braced_or_bare_reference_in_the_command_and_arguments_only() {
    use tauri_app_lib::mcp::switch::entry::launch_refs;
    let command = |command: &str, args: &[&str]| NewServer {
        name: "x".into(),
        launch: Launch::Command { command: command.into(), args: args.iter().map(|a| a.to_string()).collect() },
        env: vec![],
        headers: vec![],
    };
    let refs = |s: &NewServer| {
        let found = launch_refs(s);
        (found.braced, found.bare)
    };
    assert_eq!(refs(&command("npx", &["--root", "${HOME}"])), (true, false));
    assert_eq!(refs(&command("npx", &["--root", "$HOME"])), (false, true));
    assert_eq!(refs(&command("${HOME}/bin/tool", &[])), (true, false), "the command counts");
    assert_eq!(refs(&command("npx", &["--root=$ROOT/${SUB}"])), (true, true), "inside a longer argument, both spellings");
    assert_eq!(refs(&command("npx", &["${HOME:-/tmp}"])), (true, false), "a default is still a reference");
    // Not references: a literal dollar, a command substitution, a number, a VS Code input, a name that is no name.
    for literal in ["a$5", "$", "$$", "$(id)", "${}", "${1}", "${input:token}", "${a b}", "price: $ 5", "$-x"] {
        assert_eq!(refs(&command("npx", &[literal])), (false, false), "{literal}");
    }
    // A URL server's address is not read: the finding is about a command's arguments (the measured case).
    let url = NewServer {
        name: "x".into(),
        launch: Launch::Url { url: "https://h.example/$HOME/${X}".into(), transport: UrlTransport::StreamableHttp },
        env: vec![],
        headers: vec![],
    };
    assert_eq!(refs(&url), (false, false));
}
