//! `localStorage` persistence for the session and the theme.

use serde::{Deserialize, Serialize};

use crate::api::Auth;

const SESSION_KEY: &str = "miniflept.session";
const THEME_KEY: &str = "miniflept.theme";

/// A logged-in user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub auth: Auth,
    pub user_id: i64,
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn get(key: &str) -> Option<String> {
    local_storage()?.get_item(key).ok()?
}

fn set(key: &str, value: &str) {
    if let Some(storage) = local_storage() {
        // Storage can be full or disabled (private mode): the app still
        // works for this visit, it just won't remember.
        let _ = storage.set_item(key, value);
    }
}

fn remove(key: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.remove_item(key);
    }
}

pub fn load_session() -> Option<Session> {
    serde_json::from_str(&get(SESSION_KEY)?).ok()
}

pub fn save_session(session: &Session) {
    if let Ok(json) = serde_json::to_string(session) {
        set(SESSION_KEY, &json);
    }
}

pub fn clear_session() {
    remove(SESSION_KEY);
}

/// Colour scheme preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// Follow the operating system.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "Theme: system",
            Self::Light => "Theme: light",
            Self::Dark => "Theme: dark",
        }
    }

    const fn as_str(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
        }
    }

    pub fn load() -> Self {
        match get(THEME_KEY).as_deref() {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::System,
        }
    }

    /// Persists the choice and applies it as `<html data-theme="...">`.
    pub fn apply(self) {
        let root = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element());
        if let Some(name) = self.as_str() {
            set(THEME_KEY, name);
            if let Some(root) = root {
                let _ = root.set_attribute("data-theme", name);
            }
        } else {
            remove(THEME_KEY);
            if let Some(root) = root {
                let _ = root.remove_attribute("data-theme");
            }
        }
    }
}

/// Encodes `user:password` for HTTP Basic auth with the browser's `btoa`.
/// Returns `None` for characters `btoa` cannot encode.
pub fn basic_auth(user: &str, password: &str) -> Option<Auth> {
    web_sys::window()?
        .btoa(&format!("{user}:{password}"))
        .ok()
        .map(Auth::Basic)
}
