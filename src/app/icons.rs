//! Inline SVG icons (stroked with `currentColor`) and the feed favicon cache.

use std::collections::HashMap;

use leptos::prelude::*;

use super::store::spawn_api;
use crate::api::Client;

pub const ICON_MENU: &str = "M3 6h18M3 12h18M3 18h18";
pub const ICON_REFRESH: &str = "M21 12a9 9 0 1 1-2.6-6.4L21 8M21 3v5h-5";
pub const ICON_CHECK_ALL: &str = "M2 12.5l5 5L17.5 7M12 17l.5.5L23 7";
pub const ICON_STAR: &str =
    "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.8z";
pub const ICON_INBOX: &str = "M3 13h5l1.5 3h5l1.5-3h5M5.5 5h13L21 13v6H3v-6z";
pub const ICON_SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4";
pub const ICON_MOON: &str = "M20.5 14.5A8.5 8.5 0 1 1 9.5 3.5a7 7 0 0 0 11 11z";
pub const ICON_AUTO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 3v18";
pub const ICON_LOGOUT: &str = "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9";
pub const ICON_CHEVRON: &str = "M9 6l6 6-6 6";
pub const ICON_DOT: &str = "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z";
pub const ICON_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
pub const ICON_COMMENTS: &str =
    "M21 11.5a8.4 8.4 0 0 1-12.4 7.4L3 20.5l1.6-5.2A8.4 8.4 0 1 1 21 11.5z";

pub fn icon(d: &'static str) -> impl IntoView {
    view! {
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path d=d />
        </svg>
    }
}

/// A feed icon as a `data:` URL, once loaded.
type IconSrc = ArcRwSignal<Option<String>>;

/// Feed icons, each fetched once and shared by every view. One signal per
/// icon, so a loaded icon only updates the places showing it. They are
/// reference-counted to outlive the row that first asked for them.
#[derive(Clone, Copy)]
pub struct Favicons {
    client: StoredValue<Client>,
    icons: StoredValue<HashMap<i64, IconSrc>>,
}

impl Favicons {
    pub fn new(client: StoredValue<Client>) -> Self {
        Self {
            client,
            icons: StoredValue::new(HashMap::new()),
        }
    }

    /// The signal of an icon, fetching it the first time it is asked for.
    pub fn get(self, id: i64) -> IconSrc {
        if let Some(src) = self.icons.with_value(|m| m.get(&id).cloned()) {
            return src;
        }
        let src = IconSrc::new(None);
        self.icons.update_value(|m| {
            m.insert(id, src.clone());
        });
        let loaded = src.clone();
        spawn_api(
            self.client,
            async move |c| c.icon(id).await,
            move |data| loaded.set(Some(data)),
            // A missing icon just shows the feed's initial.
            drop,
        );
        src
    }
}

#[component]
pub fn FeedIcon(icon_id: Option<i64>, name: String) -> impl IntoView {
    let icons = expect_context::<Favicons>();
    let src = icon_id.map(|id| icons.get(id));
    move || match src.as_ref().and_then(Get::get) {
        Some(data) => view! { <img class="favicon" src=data alt="" /> }.into_any(),
        None => view! { <span class="favicon letter">{initial(&name)}</span> }.into_any(),
    }
}

/// Upper-cased first letter or digit of `name`, shown when there is no icon.
fn initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "•".to_owned(), |c| c.to_uppercase().collect())
}

#[cfg(test)]
mod tests {
    use super::initial;

    #[test]
    fn initial_skips_punctuation() {
        assert_eq!(initial("« ars technica »"), "A");
        assert_eq!(initial("…"), "•");
    }
}
