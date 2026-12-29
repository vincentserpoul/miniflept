//! Navigation: All, Read later, categories and their feeds, theme, sign out.

use std::collections::HashSet;

use leptos::ev::MouseEvent;
use leptos::prelude::*;

use super::icons::{
    FeedIcon, ICON_AUTO, ICON_CHEVRON, ICON_INBOX, ICON_LOGOUT, ICON_MOON, ICON_STAR, ICON_SUN,
    icon,
};
use super::model::{group_by_category, toggle_member};
use super::store::store;
use crate::api::{Category, Feed, View};
use crate::storage::Theme;

#[component]
pub fn Sidebar() -> impl IntoView {
    let store = store();
    let theme = expect_context::<RwSignal<Theme>>();
    let expanded = RwSignal::new(HashSet::<i64>::new());

    let groups = move || {
        store
            .feeds
            .with(|feeds| store.categories.with(|cats| group_by_category(cats, feeds)))
    };

    view! {
        <nav class="sidebar" aria-label="Feeds">
            <div class="brand">
                <img src="icons/icon.svg" alt="" width="24" height="24" />
                <div>
                    <div>"miniflept"</div>
                    <div class="versions">
                        {concat!("v", env!("CARGO_PKG_VERSION"))}
                        {move || store.server_version.get().map(|v| format!(" · miniflux {v}"))}
                    </div>
                </div>
            </div>
            <div class="nav-scroll">
                <NavItem view=View::All label="All".to_owned() glyph=ICON_INBOX />
                <NavItem view=View::Starred label="Read later".to_owned() glyph=ICON_STAR />
                <div class="section-title">"Feeds"</div>
                <For
                    each=groups
                    key=|(c, feeds)| (c.id, c.title.clone(), feeds.iter().map(|f| f.id).collect::<Vec<_>>())
                    children=move |(category, feeds)| {
                        view! { <CategoryItem category feeds expanded /> }
                    }
                />
            </div>
            <div class="sidebar-footer">
                <button
                    class="icon-btn"
                    title=move || theme.get().label()
                    aria-label=move || theme.get().label()
                    on:click=move |_| theme.update(|t| *t = t.next())
                >
                    {move || match theme.get() {
                        Theme::System => icon(ICON_AUTO).into_any(),
                        Theme::Light => icon(ICON_SUN).into_any(),
                        Theme::Dark => icon(ICON_MOON).into_any(),
                    }}
                </button>
                <button
                    class="icon-btn"
                    title="Sign out"
                    aria-label="Sign out"
                    on:click=move |_| store.logout()
                >
                    {icon(ICON_LOGOUT)}
                </button>
            </div>
        </nav>
    }
}

#[component]
fn Count(view: View) -> impl IntoView {
    let store = store();
    move || {
        store
            .unread_count(view)
            .filter(|n| *n > 0)
            .map(|n| view! { <span class="badge">{n}</span> })
    }
}

#[component]
fn NavItem(view: View, label: String, glyph: &'static str) -> impl IntoView {
    let store = store();
    view! {
        <button
            class="nav-item"
            class:active=move || store.view.get() == view
            on:click=move |_| store.select(view)
        >
            <span class="nav-icon">{icon(glyph)}</span>
            <span class="nav-label">{label}</span>
            <Count view />
        </button>
    }
}

#[component]
fn CategoryItem(
    category: Category,
    feeds: Vec<Feed>,
    expanded: RwSignal<HashSet<i64>>,
) -> impl IntoView {
    let store = store();
    let id = category.id;
    let is_open = move || expanded.with(|e| e.contains(&id));
    let toggle = move |ev: MouseEvent| {
        ev.stop_propagation();
        expanded.update(|e| toggle_member(e, id));
    };

    view! {
        <div class="category">
            <div
                class="nav-item"
                class:active=move || store.view.get() == View::Category(id)
                role="button"
                tabindex="0"
                on:click=move |_| store.select(View::Category(id))
            >
                <button
                    class="chevron"
                    class:open=is_open
                    aria-label="Expand"
                    on:click=toggle
                >
                    {icon(ICON_CHEVRON)}
                </button>
                <span class="nav-label">{category.title}</span>
                <Count view=View::Category(id) />
            </div>
            <Show when=is_open>
                {feeds
                    .iter()
                    .map(|f| {
                        let fid = f.id;
                        view! {
                            <button
                                class="nav-item feed"
                                class:active=move || store.view.get() == View::Feed(fid)
                                on:click=move |_| store.select(View::Feed(fid))
                            >
                                <FeedIcon icon_id=f.icon.map(|i| i.icon_id) name=f.title.clone() />
                                <span class="nav-label">{f.title.clone()}</span>
                                <Count view=View::Feed(fid) />
                            </button>
                        }
                    })
                    .collect_view()}
            </Show>
        </div>
    }
}
