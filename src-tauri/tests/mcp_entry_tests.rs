//! The neutral new-server entry: names only, never a value.

use tauri_app_lib::mcp::switch::entry::{
    check, name_is_refused, EntryError, EnvRef, HeaderRef, HeaderScheme, Launch, NewServer,
};

fn server(name: &str, env_var: &str, headers: Vec<HeaderRef>) -> NewServer {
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
