//! The title list: category source strip, rows, paging footer.

use std::time::Duration;

use leptos::ev::MouseEvent;
use leptos::prelude::*;

use super::icons::{FeedIcon, ICON_CHECK, ICON_COMMENTS, ICON_DOT, ICON_STAR, icon};
use super::model::{Row, category_sources};
use super::store::store;
use crate::api::View;
use crate::time;

#[component]
pub fn EntryList() -> impl IntoView {
    let store = store();
    let now = RwSignal::new(time::now());
    // Keep ages fresh while the app stays open.
    if let Ok(handle) =
        set_interval_with_handle(move || now.set(time::now()), Duration::from_secs(60))
    {
        on_cleanup(move || handle.clear());
    }

    let empty = move || {
        !store.loading.get() && store.error.with(Option::is_none) && store.rows.with(Vec::is_empty)
    };

    let next = Memo::new(move |_| store.next_section());

    view! {
        <SourceStrip />
        {move || {
            store
                .error
                .get()
                .map(|e| {
                    view! {
                        <div class="banner error" role="alert">
                            <span>{e}</span>
                            <button on:click=move |_| store.error.set(None)>"Dismiss"</button>
                        </div>
                    }
                })
        }}
        <ul class="entry-list">
            <For
                each=move || store.rows.get()
                key=|r| r.id
                children=move |row| view! { <EntryRow row now /> }
            />
        </ul>
        <Show when=empty>
            <div class="empty">
                <div class="empty-check">{icon(ICON_CHECK)}</div>
                <p>"You're all caught up."</p>
            </div>
        </Show>
        <div class="sentinel" node_ref=store.sentinel></div>
        <div class="list-footer">
            {move || {
                if store.loading.get() {
                    view! { <div class="spinner" aria-label="Loading"></div> }.into_any()
                } else if store.has_more.get() {
                    view! {
                        <button class="ghost" on:click=move |_| store.load_more()>
                            "Load more"
                        </button>
                    }
                        .into_any()
                } else {
                    ().into_any()
                }
            }}
            {move || {
                next.get()
                    .filter(|_| !store.loading.get())
                    .map(|view| {
                        view! {
                            <button class="ghost next" on:click=move |_| store.select(view)>
                                "Next: "
                                {move || store.view_title(view)}
                                {move || store.unread_count(view).map(|n| format!(" ({n})"))}
                            </button>
                        }
                    })
            }}
        </div>
    }
}

/// Display form of an unread count in a source chip.
fn chip_count(n: i64) -> String {
    if n > 999 {
        "999+".to_owned()
    } else {
        n.to_string()
    }
}

/// In a category, one chip per feed with unread entries (icon plus count),
/// most unread first, on a single scrollable line. A chip opens its feed.
#[component]
fn SourceStrip() -> impl IntoView {
    let store = store();
    let sources = Memo::new(move |_| {
        let View::Category(category) = store.view.get() else {
            return Vec::new();
        };
        store
            .unreads
            .with(|u| store.feeds.with(|fs| category_sources(fs, u, category)))
    });

    view! {
        <Show when=move || sources.with(|s| !s.is_empty())>
            <nav class="sources" aria-label="Sources">
                <For
                    each=move || sources.get()
                    key=|(f, n)| (f.id, *n)
                    children=move |(feed, n)| {
                        let fid = feed.id;
                        view! {
                            <button
                                class="source-chip"
                                title=format!("{} · {n} unread", feed.title)
                                on:click=move |_| store.select(View::Feed(fid))
                            >
                                <FeedIcon icon_id=feed.icon.map(|i| i.icon_id) name=feed.title.clone() />
                                <span class="chip-count">{chip_count(n)}</span>
                            </button>
                        }
                    }
                />
            </nav>
        </Show>
    }
}

#[component]
fn EntryRow(row: Row, now: RwSignal<i64>) -> impl IntoView {
    let store = store();
    let id = row.id;
    let unread = Memo::new(move |_| store.unread.with(|u| u.contains(&id)));
    let starred = Memo::new(move |_| store.starred.with(|s| s.contains(&id)));
    let published = row.published;
    let age = move || published.map(|p| time::relative_age(now.get() - p));

    let on_open = move |_| store.set_read(&[id], true);
    let on_aux = move |ev: MouseEvent| {
        // Middle click opens a tab too; ignore right click.
        if ev.button() == 1 {
            store.set_read(&[id], true);
        }
    };
    let toggle_read = move |_| store.set_read(&[id], unread.get_untracked());
    let toggle_star = move |_| store.toggle_star(id);

    view! {
        <li class="entry" class:unread=unread data-id=id>
            <button
                class="star"
                class:on=starred
                title=move || if starred.get() { "Remove from Read later" } else { "Read later" }
                aria-label="Read later"
                aria-pressed=move || starred.get().to_string()
                on:click=toggle_star
            >
                {icon(ICON_STAR)}
            </button>
            <span class="source">
                <FeedIcon icon_id=row.icon_id name=row.feed_title.clone() />
                <span class="source-name">{row.feed_title.clone()}</span>
            </span>
            <span class="title-cell">
                <a
                    class="title"
                    href=row.url
                    target="_blank"
                    rel="noopener noreferrer"
                    on:click=on_open
                    on:auxclick=on_aux
                >
                    {row.title}
                </a>
                {row.byline.map(|b| view! { <span class="byline">{b}</span> })}
                {row
                    .comments_url
                    .map(|href| {
                        view! {
                            <a
                                class="comments"
                                href=href
                                target="_blank"
                                rel="noopener noreferrer"
                                title="Comments"
                                aria-label="Comments"
                                on:click=on_open
                                on:auxclick=on_aux
                            >
                                {icon(ICON_COMMENTS)}
                            </a>
                        }
                    })}
            </span>
            <span class="age">{age}</span>
            <button
                class="read-toggle"
                title=move || if unread.get() { "Mark as read" } else { "Keep unread" }
                aria-label=move || if unread.get() { "Mark as read" } else { "Keep unread" }
                on:click=toggle_read
            >
                {move || if unread.get() { icon(ICON_CHECK).into_any() } else { icon(ICON_DOT).into_any() }}
            </button>
        </li>
    }
}
