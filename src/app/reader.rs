//! The signed-in screen: sidebar, top bar and title list.

use leptos::ev;
use leptos::prelude::*;

use super::entries::EntryList;
use super::icons::{Favicons, ICON_CHECK_ALL, ICON_MENU, ICON_REFRESH, icon};
use super::sidebar::Sidebar;
use super::store::{Store, store};
use crate::api::View;
use crate::storage::Session;

#[component]
pub fn Reader(session: Session, signed_in: RwSignal<Option<Session>>) -> impl IntoView {
    let store = Store::new(session, signed_in);
    provide_context(store);
    provide_context(Favicons::new(store.client));

    store.load_sidebar();
    store.load_server_version();
    // Shift+A marks the displayed list read, as in Feedly.
    let shortcut = window_event_listener(ev::keydown, move |ev| {
        let plain_shift = ev.shift_key() && !ev.ctrl_key() && !ev.meta_key() && !ev.alt_key();
        if plain_shift && !ev.repeat() && ev.key().eq_ignore_ascii_case("a") {
            ev.prevent_default();
            store.mark_all_read();
        }
    });
    on_cleanup(move || shortcut.remove());
    Effect::new(move |_| {
        store.view.track();
        store.unread_only.track();
        store.reload_entries();
    });

    view! {
        <div class="app" class:sidebar-open=store.sidebar_open>
            <Sidebar />
            <div class="backdrop" on:click=move |_| store.sidebar_open.set(false)></div>
            <div class="content">
                <TopBar />
                <main class="entries" node_ref=store.list on:scroll=move |_| store.on_scroll()>
                    <EntryList />
                </main>
            </div>
        </div>
    }
}

#[component]
fn TopBar() -> impl IntoView {
    let store = store();
    let title = move || store.view_title(store.view.get());
    let count = move || {
        store
            .unread_count(store.view.get())
            .filter(|n| *n > 0)
            .map(|n| view! { <span class="count">{n}" unread"</span> })
    };

    view! {
        <header class="topbar">
            <button
                class="icon-btn menu"
                title="Feeds"
                aria-label="Feeds"
                on:click=move |_| store.sidebar_open.update(|o| *o = !*o)
            >
                {icon(ICON_MENU)}
            </button>
            <div class="heading">
                <h1>{title}</h1>
                {count}
            </div>
            <Show when=move || store.view.get() != View::Starred>
                <div class="seg">
                    <button
                        class:active=store.unread_only
                        on:click=move |_| store.unread_only.set(true)
                    >
                        "Unread"
                    </button>
                    <button
                        class:active=move || !store.unread_only.get()
                        on:click=move |_| store.unread_only.set(false)
                    >
                        "All"
                    </button>
                </div>
                <button
                    class="icon-btn"
                    title="Mark all as read (Shift+A)"
                    aria-label="Mark all as read"
                    on:click=move |_| store.mark_all_read()
                >
                    {icon(ICON_CHECK_ALL)}
                </button>
            </Show>
            <button
                class="icon-btn"
                class:spinning=store.refreshing
                title="Fetch new articles"
                aria-label="Fetch new articles"
                aria-busy=move || store.refreshing.get().to_string()
                on:click=move |_| store.refresh()
            >
                {icon(ICON_REFRESH)}
            </button>
        </header>
    }
}
