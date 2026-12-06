//! Leptos components and reader state.
//!
//! - `model`: plain data and pure functions (unit-tested)
//! - `store`: reader state and API side effects
//! - `icons`: inline SVG icons and the favicon cache
//! - `login`, `reader`, `sidebar`, `entries`: components

mod entries;
mod icons;
mod login;
mod model;
mod reader;
mod sidebar;
mod store;

use leptos::prelude::*;

use crate::storage::{self, Theme};
use login::Login;
use reader::Reader;

#[component]
pub fn App() -> impl IntoView {
    let theme = RwSignal::new(Theme::load());
    Effect::new(move |_| theme.get().apply());
    provide_context(theme);

    let session = RwSignal::new(storage::load_session());

    move || match session.get() {
        Some(s) => view! { <Reader session=s signed_in=session /> }.into_any(),
        None => view! { <Login signed_in=session /> }.into_any(),
    }
}
