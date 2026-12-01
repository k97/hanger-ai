//! Which model a provider's run uses: the list the provider offers (chat models
//! that can call tools), a default picked by name, and the person's choice kept
//! as `agent_model_<provider>`. Every failure is a fixed code; a response body
//! is never copied into one. The functions take the origin and the store as
//! parameters, so a test points them at a loopback listener and a temp file.
//!
//! The default is the small, fast family (`haiku`, `mini`, `flash`) by name,
//! newest first; for Gemini a stable `flash-lite` leads (see `default_model`). No model id is written down here: with no match there is no
//! default, and a run then ends `no_model`.
//!
//! Where the response shapes were read, 2026-11-30: Anthropic
//! platform.claude.com/docs/en/api/models/list (`id`, `created_at`), OpenAI
//! developers.openai.com/api/reference/resources/models/methods/list (`id`,
//! `created`), Gemini aistudio.google.com/api-reference/models (`name` as
//! `models/<id>`, `supportedGenerationMethods`). The wire module parses them.

use std::time::Duration;

use serde::Serialize;

use super::key::KeySource;
use super::keystore::{Provider, SecretKey};
use super::wire::{http_client, read_body, wire, BodyError, ModelInfo};
use crate::preferences::PreferencesStore;

/// The preference holding which provider the Ask bar runs.
pub const PROVIDER_PREF: &str = "agent_provider";
/// `set_agent_provider`'s word for "no pick": the first keyed provider, by the fixed order.
const AUTO: &str = "auto";
const LIST_TIMEOUT: Duration = Duration::from_secs(20);
const MODEL_ID_MAX: usize = 100;

/// The preference holding `provider`'s chosen model.
pub fn model_pref(provider: Provider) -> String {
    format!("agent_model_{}", provider.id())
}

fn unreadable<E>(_: E) -> String {
    "settings_unreadable".to_string()
}

/// What `list_ai_models` sends: the usable ids and the one in force.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelChoices {
    pub models: Vec<String>,
    pub selected: Option<String>,
}

/// One provider in the Ask bar's picker. `model` is what is stored, unchecked
/// against the provider's list (that needs a call); `None` until one is picked.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProviderSetup {
    pub provider: Provider,
    pub state: KeySource,
    pub model: Option<String>,
}

/// What `get_agent_setup` sends. No key: `state` says where one comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentSetup {
    pub providers: Vec<ProviderSetup>,
    pub selected: Option<Provider>,
    /// No provider has been picked (or the one picked lost its key): `selected` is the first keyed one, not a choice.
    pub auto: bool,
    pub busy: bool,
}

fn has_any(id: &str, words: &[&str]) -> bool {
    words.iter().any(|w| id.contains(w))
}

/// Whether `m` is a chat model that can call tools, by the rules of its provider.
fn is_chat_model(provider: Provider, m: &ModelInfo) -> bool {
    let id = m.id.to_lowercase();
    match provider {
        Provider::Anthropic => true,
        Provider::OpenAi => {
            let o_series = id.strip_prefix('o').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
            (id.starts_with("gpt-") || o_series || id.starts_with("chatgpt"))
                && !has_any(&id, &["audio", "realtime", "transcribe", "tts", "image", "embedding", "moderation", "search"])
        }
        Provider::Gemini => {
            m.methods.iter().any(|x| x == "generateContent") && !has_any(&id, &["embedding", "image", "tts", "live", "aqa"])
        }
    }
}

/// The chat models `provider` offers. `Err` is a fixed code: `authentication_failed`,
/// `rate_limited`, `provider_error`, or `unreachable` (no connection, no TLS, no reply).
/// One page is asked for (see `wire`'s doc comment); the reply is read whole up to
/// `wire::MAX_BODY_BYTES`, and a longer one is `provider_error`.
pub async fn list_models(provider: Provider, base_url: &str, key: &SecretKey) -> Result<Vec<ModelInfo>, String> {
    let w = wire(provider);
    let req = w.models_request(base_url, key).map_err(|f| f.code().to_string())?;
    let client = http_client(LIST_TIMEOUT).map_err(|_| "unreachable".to_string())?;
    let res = client.request(req.method, &req.url).headers(req.headers).send().await.map_err(|_| "unreachable".to_string())?;
    let status = res.status().as_u16();
    let body = read_body(res).await.map_err(|e| match e {
        BodyError::TooLong => "provider_error".to_string(),
        BodyError::Read(_) => "unreachable".to_string(),
    })?;
    let all = w.parse_models(status, &body).map_err(|f| f.code().to_string())?;
    Ok(all.into_iter().filter(|m| is_chat_model(provider, m)).collect())
}

/// The version in a model's name as numbers: the first run of one- or
/// two-digit parts (`4.1`, `4-5`), so a date suffix such as `-2025-08-07` or
/// `-20251001` is not read as one. `gpt-4o-mini` is `[4]`.
fn version(id: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for tok in id.split('-') {
        let (mut whole, mut got) = (true, false);
        for part in tok.split('.') {
            let n = part.bytes().take_while(|b| b.is_ascii_digit()).count();
            if !(1..=2).contains(&n) {
                whole = false;
                break;
            }
            out.push(part[..n].parse().unwrap_or(0));
            got = true;
            if n != part.len() {
                whole = false;
                break;
            }
        }
        if !whole && (got || !out.is_empty()) {
            break;
        }
    }
    out
}

/// The default model: the newest of the provider's small fast family, by name.
/// Newest is the provider's own `created`, else the version in the name.
/// `None` when nothing matches.
pub fn default_model(provider: Provider, models: &[ModelInfo]) -> Option<String> {
    let wanted = |id: &str| match provider {
        Provider::Anthropic => id.contains("haiku"),
        Provider::OpenAi => id.starts_with("gpt-") && id.contains("mini"),
        Provider::Gemini => id.contains("flash") && !has_any(id, &["image", "tts", "live"]),
    };
    // Gemini: a stable flash-lite first (fast and cheap), the `-latest` alias before the rest since an
    // alias survives a retirement, then a stable flash; a preview or experimental one only when nothing
    // else is there. Names do not say which a key can call (2026-11-30: `gemini-2.5-flash` listed and 404).
    let rank = |id: &str| {
        let stable = !has_any(id, &["preview", "exp"]);
        let lite = stable && id.contains("lite");
        (provider == Provider::Gemini).then_some((lite, stable, lite && id.ends_with("-latest")))
    };
    models
        .iter()
        .filter(|m| is_chat_model(provider, m) && wanted(&m.id.to_lowercase()))
        .max_by_key(|m| (rank(&m.id.to_lowercase()), m.created, version(&m.id), m.id.clone()))
        .map(|m| m.id.clone())
}

/// The listing and the model in force: the stored one if the provider still
/// lists it, else the default, which is then stored. Nothing is stored when
/// there is no default. `Err` is a listing code or `settings_unreadable`.
pub async fn model_choices(prefs: &PreferencesStore, provider: Provider, base_url: &str, key: &SecretKey) -> Result<ModelChoices, String> {
    let listed = list_models(provider, base_url, key).await?;
    let stored = prefs.get_preference(&model_pref(provider)).map_err(unreadable)?;
    let kept = stored.clone().filter(|s| listed.iter().any(|m| &m.id == s));
    let selected = kept.or_else(|| default_model(provider, &listed));
    if selected.is_some() && selected != stored {
        prefs.set_preference(&model_pref(provider), selected.as_deref().unwrap_or_default()).map_err(unreadable)?;
    }
    Ok(ModelChoices { models: listed.into_iter().map(|m| m.id).collect(), selected })
}

/// The model a run uses. `Err` is `no_model` when the provider's list gave
/// nothing usable, else the code `model_choices` gives.
pub async fn resolve_model(prefs: &PreferencesStore, provider: Provider, base_url: &str, key: &SecretKey) -> Result<String, String> {
    model_choices(prefs, provider, base_url, key).await?.selected.ok_or_else(|| "no_model".to_string())
}

/// A model id the person may store: letters, digits and `._:/-`, 1 to 100 of
/// them, and nothing that reads as a path (`..`, a leading `/`). It goes into a
/// request (a URL path for Gemini), so it is held to what an id looks like.
fn valid_model(id: &str) -> bool {
    (1..=MODEL_ID_MAX).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
        && !id.contains("..")
        && !id.starts_with('/')
}

/// What `set_ai_model` does. `Err` is `unknown_provider`, `invalid_model` or `settings_unreadable`.
/// It does not ask the provider whether the model exists; a stale pick is replaced the next time it is resolved.
pub fn set_model(prefs: &PreferencesStore, provider: &str, model: &str) -> Result<(), String> {
    let provider = Provider::parse(provider).ok_or("unknown_provider")?;
    if !valid_model(model) {
        return Err("invalid_model".to_string());
    }
    prefs.set_preference(&model_pref(provider), model).map_err(unreadable)
}

fn has_key(status: &[(Provider, KeySource)], provider: Provider) -> bool {
    status.iter().any(|&(p, s)| p == provider && s != KeySource::None)
}

/// The provider the person picked: the stored one, if it still has a key.
fn picked_provider(stored: Option<&str>, status: &[(Provider, KeySource)]) -> Option<Provider> {
    stored.and_then(Provider::parse).filter(|&p| has_key(status, p))
}

/// The provider a run uses: the stored one if it has a key, else the first of
/// Anthropic, OpenAI, Gemini that has one, else none.
pub fn choose_provider(stored: Option<&str>, status: &[(Provider, KeySource)]) -> Option<Provider> {
    picked_provider(stored, status).or_else(|| Provider::ALL.into_iter().find(|&p| has_key(status, p)))
}

/// What `set_agent_provider` does. `Err` is `unknown_provider`, `no_key` or `settings_unreadable`.
/// `"auto"` stores itself, which `Provider::parse` reads as no pick: Auto needs no key and leaves the models alone.
pub fn set_provider(prefs: &PreferencesStore, status: &[(Provider, KeySource)], provider: &str) -> Result<(), String> {
    if provider == AUTO {
        return prefs.set_preference(PROVIDER_PREF, AUTO).map_err(unreadable);
    }
    let provider = Provider::parse(provider).ok_or("unknown_provider")?;
    if !has_key(status, provider) {
        return Err("no_key".to_string());
    }
    prefs.set_preference(PROVIDER_PREF, provider.id()).map_err(unreadable)
}

/// What `get_agent_setup` does, with the key states and the busy flag passed in.
pub fn agent_setup(prefs: &PreferencesStore, status: &[(Provider, KeySource)], busy: bool) -> Result<AgentSetup, String> {
    let providers = status
        .iter()
        .map(|&(provider, state)| {
            Ok(ProviderSetup { provider, state, model: prefs.get_preference(&model_pref(provider)).map_err(unreadable)? })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let stored = prefs.get_preference(PROVIDER_PREF).map_err(unreadable)?;
    let auto = picked_provider(stored.as_deref(), status).is_none();
    Ok(AgentSetup { providers, selected: choose_provider(stored.as_deref(), status), auto, busy })
}
