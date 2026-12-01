//! Where the person's provider keys are saved: the macOS Keychain, behind a
//! trait so every test runs on `MemoryStore`. A key is write-only from the
//! webview's side (it goes in once, nothing returns it), and no error here
//! carries a platform message: a Keychain error string must not reach the
//! webview or a log.
//!
//! The `keyring` crate, read 2026-11-30:
//! - crates.io/crates/keyring and docs.rs/crate/keyring/4.2.0/features: 4.2.0,
//!   "MIT OR Apache-2.0". 4.x is a thin shim over `keyring-core` plus one store
//!   crate per platform. Its `default` feature is `v1`, which provides `Entry`
//!   and enables `apple-native-keyring-store/keychain` (macOS), plus the
//!   Windows and Secret Service stores, which are target-gated and not built on
//!   a Mac. Without `v1` or `cli` the crate fails to compile, so `v1` is the
//!   smallest macOS configuration the crate itself offers.
//! - keyring-core 1.1.0 `Error` (docs.rs/keyring-core/1.1.0, `delete_credential`
//!   docs): a missing entry is `Error::NoEntry` from `get_password` and from
//!   `delete_credential`; a store that did not initialise is
//!   `Error::NoDefaultStore`. apple-native-keyring-store 1.0.3 (`decode_error`,
//!   read from source) maps errSecItemNotFound to `NoEntry` and a read-only,
//!   removed, corrupt or other-app-owned keychain to `NoStorageAccess`; every
//!   other code, a denied access prompt among them, is `PlatformFailure`.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// The longest key accepted, in bytes. Real keys are well under 200.
const MAX_KEY_BYTES: usize = 512;
/// The Keychain item's service name; the account is `Provider::id()`.
const SERVICE: &str = "com.rkarthik.hanger.ai-keys";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Anthropic,
    OpenAi,
    Gemini,
}

impl Provider {
    /// In the order the Ask bar's picker offers them.
    pub const ALL: [Provider; 3] = [Provider::Anthropic, Provider::OpenAi, Provider::Gemini];

    pub fn id(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::Gemini => "gemini",
        }
    }

    /// Exact match on the id: nothing is trimmed or case-folded, so a path-like
    /// string can never name a provider.
    pub fn parse(id: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.id() == id)
    }

    /// The login-shell variables that can hold this provider's key, first one wins.
    pub fn env_vars(self) -> &'static [&'static str] {
        match self {
            Provider::Anthropic => &["ANTHROPIC_API_KEY"],
            Provider::OpenAi => &["OPENAI_API_KEY"],
            Provider::Gemini => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        }
    }
}

/// A saved key, held for one request. No `Debug`, `Display`, `Clone` or
/// `Serialize`, so it cannot reach a log or the webview by accident; `expose`
/// is called only where the request header is built.
///
/// ```compile_fail
/// fn show(key: tauri_app_lib::agent::keystore::SecretKey) -> String {
///     format!("{:?}", key)
/// }
/// ```
pub struct SecretKey(String);

impl SecretKey {
    /// A key read from the login shell, held the same way a saved one is.
    pub(crate) fn new(value: String) -> Self {
        SecretKey(value)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Fixed on purpose: no variant holds text from the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    /// The store could not be reached or failed.
    Unavailable,
    /// The store said no: read-only, removed, corrupt, or the item belongs to another app.
    /// A denied access prompt is not this; the platform reports it as a plain failure.
    Refused,
    Empty,
    TooLong,
}

pub trait KeyStore: Send + Sync {
    fn get(&self, provider: Provider) -> Result<Option<SecretKey>, KeyError>;
    fn set(&self, provider: Provider, value: &str) -> Result<(), KeyError>;
    /// Deleting a key that is not there is `Ok`.
    fn delete(&self, provider: Provider) -> Result<(), KeyError>;
}

/// What `set` stores: the value without one trailing newline (a paste usually
/// brings one), refused when empty or over the limit.
fn clean(value: &str) -> Result<&str, KeyError> {
    if value.trim().is_empty() {
        return Err(KeyError::Empty);
    }
    let value = value.strip_suffix('\n').map_or(value, |v| v.strip_suffix('\r').unwrap_or(v));
    if value.len() > MAX_KEY_BYTES {
        return Err(KeyError::TooLong);
    }
    Ok(value)
}

/// For tests and the debug mock override; keeps keys for the life of the process.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<Provider, String>>);

impl MemoryStore {
    fn slots(&self) -> Result<std::sync::MutexGuard<'_, HashMap<Provider, String>>, KeyError> {
        self.0.lock().map_err(|_| KeyError::Unavailable)
    }
}

impl KeyStore for MemoryStore {
    fn get(&self, provider: Provider) -> Result<Option<SecretKey>, KeyError> {
        Ok(self.slots()?.get(&provider).cloned().map(SecretKey))
    }

    fn set(&self, provider: Provider, value: &str) -> Result<(), KeyError> {
        let value = clean(value)?;
        self.slots()?.insert(provider, value.to_string());
        Ok(())
    }

    fn delete(&self, provider: Provider) -> Result<(), KeyError> {
        self.slots()?.remove(&provider);
        Ok(())
    }
}

/// The macOS Keychain. Nothing but `lib.rs` builds one, and no test does
/// (`agent_keystore_tests.rs` guards that).
pub struct KeychainStore;

fn entry(provider: Provider) -> Result<keyring::Entry, KeyError> {
    keyring::Entry::new(SERVICE, provider.id()).map_err(from_platform)
}

/// The platform's error, reduced to a kind. The message is dropped here.
fn from_platform(e: keyring::Error) -> KeyError {
    match e {
        keyring::Error::NoStorageAccess(_) => KeyError::Refused,
        _ => KeyError::Unavailable,
    }
}

impl KeyStore for KeychainStore {
    fn get(&self, provider: Provider) -> Result<Option<SecretKey>, KeyError> {
        match entry(provider)?.get_password() {
            Ok(v) if v.is_empty() => Ok(None),
            Ok(v) => Ok(Some(SecretKey(v))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(from_platform(e)),
        }
    }

    fn set(&self, provider: Provider, value: &str) -> Result<(), KeyError> {
        let value = clean(value)?;
        entry(provider)?.set_password(value).map_err(from_platform)
    }

    fn delete(&self, provider: Provider) -> Result<(), KeyError> {
        match entry(provider)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(from_platform(e)),
        }
    }
}

/// What a dev build swaps in for the Keychain under `HANGER_DEV_NO_KEYCHAIN=1`
/// (`lib.rs` → `key_store`): it holds nothing and never calls the platform, so
/// no access prompt appears and a lookup falls through to the login shell. A
/// write is refused rather than dropped, so Settings cannot report a key saved
/// that was not.
pub struct NoKeychain;

impl KeyStore for NoKeychain {
    fn get(&self, _: Provider) -> Result<Option<SecretKey>, KeyError> {
        Ok(None)
    }

    fn set(&self, _: Provider, _: &str) -> Result<(), KeyError> {
        Err(KeyError::Unavailable)
    }

    fn delete(&self, _: Provider) -> Result<(), KeyError> {
        Err(KeyError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_errors_lose_their_message_and_keep_their_kind() {
        let denied = keyring::Error::NoStorageAccess("secret text".into());
        assert_eq!(from_platform(denied), KeyError::Refused);
        for e in [
            keyring::Error::PlatformFailure("secret text".into()),
            keyring::Error::NoDefaultStore,
            keyring::Error::NoEntry,
            keyring::Error::BadEncoding(vec![0xff]),
        ] {
            assert_eq!(from_platform(e), KeyError::Unavailable);
        }
    }
}
