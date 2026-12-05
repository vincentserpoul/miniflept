//! Leptos components: login screen, sidebar, title list.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use leptos::ev::{self, MouseEvent, SubmitEvent};
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::api::{ApiError, Auth, Category, Client, Entry, EntryPage, Feed, Status, View};
use crate::storage::{self, Session, Theme};
use crate::time;

/// Debounce before a scroll is examined for read/load-more.
const SCROLL_DEBOUNCE: Duration = Duration::from_millis(150);

// -----------------------------------------------------------------------------
// Icons (inline SVG, stroked with currentColor)
// -----------------------------------------------------------------------------

const ICON_MENU: &str = "M3 6h18M3 12h18M3 18h18";
const ICON_REFRESH: &str = "M21 12a9 9 0 1 1-2.6-6.4L21 8M21 3v5h-5";
const ICON_CHECK_ALL: &str = "M2 12.5l5 5L17.5 7M12 17l.5.5L23 7";
const ICON_STAR: &str =
    "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.8z";
const ICON_INBOX: &str = "M3 13h5l1.5 3h5l1.5-3h5M5.5 5h13L21 13v6H3v-6z";
const ICON_SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4";
const ICON_MOON: &str = "M20.5 14.5A8.5 8.5 0 1 1 9.5 3.5a7 7 0 0 0 11 11z";
const ICON_AUTO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 3v18";
const ICON_LOGOUT: &str = "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9";
const ICON_CHEVRON: &str = "M9 6l6 6-6 6";
const ICON_DOT: &str = "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z";
const ICON_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";

fn icon(d: &'static str) -> impl IntoView {
    view! {
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path d=d />
        </svg>
    }
}

// -----------------------------------------------------------------------------
// App root
// -----------------------------------------------------------------------------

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

// -----------------------------------------------------------------------------
// Login
// -----------------------------------------------------------------------------

#[component]
fn Login(signed_in: RwSignal<Option<Session>>) -> impl IntoView {
    let use_token = RwSignal::new(true);
    let token = RwSignal::new(String::new());
    let user = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);

    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let auth = if use_token.get_untracked() {
            Auth::Token(token.get_untracked().trim().to_owned())
        } else if let Some(auth) =
            Auth::basic(user.get_untracked().trim(), &password.get_untracked())
        {
            auth
        } else {
            error.set(Some(
                "Username or password has unsupported characters; use an API token.".into(),
            ));
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match Client::new(auth.clone()).me().await {
                Ok(me) => {
                    let s = Session {
                        auth,
                        user_id: me.id,
                    };
                    storage::save_session(&s);
                    signed_in.set(Some(s));
                }
                Err(e) => {
                    error.set(Some(e.to_string()));
                    busy.set(false);
                }
            }
        });
    };

    view! {
        <div class="login">
            <form class="login-card" on:submit=submit>
                <img class="login-logo" src="icons/icon.svg" alt="" width="56" height="56" />
                <h1>"miniflept"</h1>
                <p class="muted">"Sign in to your Miniflux server"</p>
                <div class="seg wide" role="tablist">
                    <button
                        type="button"
                        class:active=use_token
                        on:click=move |_| use_token.set(true)
                    >
                        "API token"
                    </button>
                    <button
                        type="button"
                        class:active=move || !use_token.get()
                        on:click=move |_| use_token.set(false)
                    >
                        "Password"
                    </button>
                </div>
                <Show
                    when=move || use_token.get()
                    fallback=move || {
                        view! {
                            <label>
                                "Username"
                                <input type="text" autocomplete="username" required bind:value=user />
                            </label>
                            <label>
                                "Password"
                                <input
                                    type="password"
                                    autocomplete="current-password"
                                    required
                                    bind:value=password
                                />
                            </label>
                        }
                    }
                >
                    <label>
                        "API token"
                        <input type="password" autocomplete="off" required bind:value=token />
                        <small class="muted">"Miniflux → Settings → API Keys"</small>
                    </label>
                </Show>
                {move || error.get().map(|e| view! { <p class="error">{e}</p> })}
                <button class="primary" type="submit" disabled=busy>
                    {move || if busy.get() { "Signing in…" } else { "Sign in" }}
                </button>
            </form>
        </div>
    }
}

// -----------------------------------------------------------------------------
// Reader state
// -----------------------------------------------------------------------------

/// One line of the title list. Plain data: its read/starred state lives in
/// the `Store` sets, so no reactive value outlives the reader.
#[derive(Clone, Debug)]
struct Row {
    id: i64,
    title: String,
    url: String,
    feed_id: i64,
    feed_title: String,
    icon_id: Option<i64>,
    published: Option<i64>,
}

impl Row {
    fn new(e: Entry) -> Self {
        let title = if e.title.trim().is_empty() {
            e.url.clone()
        } else {
            e.title
        };
        Self {
            id: e.id,
            title,
            published: time::parse_rfc3339(&e.published_at),
            url: e.url,
            feed_id: e.feed.id,
            feed_title: e.feed.title,
            icon_id: e.feed.icon.map(|i| i.icon_id),
        }
    }
}

/// Server-side offset of the next page: the loaded rows the server still
/// lists for `view`. Rows read while listing unread, or unstarred in "Read
/// later", have left the server's list; counting them would skip entries.
fn next_offset(
    rows: &[Row],
    view: View,
    unread_only: bool,
    unread: &HashSet<i64>,
    starred: &HashSet<i64>,
) -> usize {
    rows.iter()
        .filter(|r| match view {
            View::Starred => starred.contains(&r.id),
            View::All | View::Category(_) | View::Feed(_) => !unread_only || unread.contains(&r.id),
        })
        .count()
}

/// Adds `ids` to `set`, or removes them from it.
fn set_members(set: &mut HashSet<i64>, ids: &[i64], member: bool) {
    for id in ids {
        if member {
            set.insert(*id);
        } else {
            set.remove(id);
        }
    }
}

/// Runs an API call in the background, handing its result to `done` and its
/// error to `fail`. Nothing runs once `client`'s owner is gone.
fn spawn_api<T: 'static>(
    client: StoredValue<Client>,
    call: impl AsyncFnOnce(Client) -> Result<T, ApiError> + 'static,
    done: impl FnOnce(T) + 'static,
    fail: impl FnOnce(ApiError) + 'static,
) {
    let Some(client) = client.try_get_value() else {
        return;
    };
    spawn_local(async move {
        match call(client).await {
            Ok(value) => done(value),
            Err(e) => fail(e),
        }
    });
}

/// Feed icons as `data:` URLs, each fetched once and shared by every view.
#[derive(Clone, Copy)]
struct Icons {
    client: StoredValue<Client>,
    loaded: RwSignal<HashMap<i64, String>>,
    requested: StoredValue<HashSet<i64>>,
}

impl Icons {
    fn new(client: StoredValue<Client>) -> Self {
        Self {
            client,
            loaded: RwSignal::new(HashMap::new()),
            requested: StoredValue::new(HashSet::new()),
        }
    }

    /// Fetches an icon unless already requested; `src` returns it once loaded.
    fn request(self, id: i64) {
        if self.requested.try_update_value(|r| r.insert(id)) == Some(true) {
            spawn_api(
                self.client,
                async move |c| c.icon(id).await,
                move |src| {
                    self.loaded.update(|m| {
                        m.insert(id, src);
                    });
                },
                // A missing icon just shows the feed's initial.
                drop,
            );
        }
    }

    fn src(self, id: i64) -> Option<String> {
        self.loaded.with(|m| m.get(&id).cloned())
    }
}

/// Everything the reader screen shares, `Copy` so closures can capture it.
/// All of it is created by `<Reader>`, so it lives exactly as long as it.
#[derive(Clone, Copy)]
struct Store {
    client: StoredValue<Client>,
    user_id: i64,
    signed_in: RwSignal<Option<Session>>,
    categories: RwSignal<Vec<Category>>,
    feeds: RwSignal<Vec<Feed>>,
    unreads: RwSignal<HashMap<i64, i64>>,
    view: RwSignal<View>,
    unread_only: RwSignal<bool>,
    rows: RwSignal<Vec<Row>>,
    /// Ids of listed entries that are unread.
    unread: RwSignal<HashSet<i64>>,
    /// Ids of listed entries that are starred.
    starred: RwSignal<HashSet<i64>>,
    /// Entries the user explicitly marked unread: scrolling past them must not
    /// mark them read again.
    keep_unread: StoredValue<HashSet<i64>>,
    has_more: RwSignal<bool>,
    loading: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    sidebar_open: RwSignal<bool>,
    /// Bumped whenever the list is reset so late pages of an old view are dropped.
    generation: StoredValue<u64>,
    scroll_pending: StoredValue<bool>,
    list: NodeRef<html::Main>,
    sentinel: NodeRef<html::Div>,
}

impl Store {
    fn new(session: Session, signed_in: RwSignal<Option<Session>>) -> Self {
        Self {
            client: StoredValue::new(Client::new(session.auth)),
            user_id: session.user_id,
            signed_in,
            categories: RwSignal::new(Vec::new()),
            feeds: RwSignal::new(Vec::new()),
            unreads: RwSignal::new(HashMap::new()),
            view: RwSignal::new(View::All),
            unread_only: RwSignal::new(true),
            rows: RwSignal::new(Vec::new()),
            unread: RwSignal::new(HashSet::new()),
            starred: RwSignal::new(HashSet::new()),
            keep_unread: StoredValue::new(HashSet::new()),
            has_more: RwSignal::new(false),
            loading: RwSignal::new(false),
            error: RwSignal::new(None),
            sidebar_open: RwSignal::new(false),
            generation: StoredValue::new(0),
            scroll_pending: StoredValue::new(false),
            list: NodeRef::new(),
            sentinel: NodeRef::new(),
        }
    }

    /// Runs an API call in the background; errors are shown or sign out.
    fn api<T: 'static>(
        self,
        call: impl AsyncFnOnce(Client) -> Result<T, ApiError> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        spawn_api(self.client, call, done, move |e| self.fail(&e));
    }

    fn fail(self, e: &ApiError) {
        self.loading.set(false);
        if *e == ApiError::Unauthorized {
            self.logout();
        } else {
            self.error.set(Some(e.to_string()));
        }
    }

    fn logout(self) {
        storage::clear_session();
        self.signed_in.set(None);
    }

    fn load_sidebar(self) {
        self.api(
            async |c| Ok((c.categories().await?, c.feeds().await?, c.counters().await?)),
            move |(mut categories, mut feeds, counters)| {
                categories.sort_by_key(|c| c.title.to_lowercase());
                feeds.sort_by_key(|f| f.title.to_lowercase());
                self.categories.set(categories);
                self.feeds.set(feeds);
                self.unreads.set(counters.unreads);
            },
        );
    }

    fn refresh_counters(self) {
        self.api(
            async |c| c.counters().await,
            move |c| {
                self.unreads.set(c.unreads);
            },
        );
    }

    /// Clears the list and loads the first page of the current view.
    fn reload_entries(self) {
        self.generation.update_value(|g| *g = g.wrapping_add(1));
        self.rows.set(Vec::new());
        self.unread.set(HashSet::new());
        self.starred.set(HashSet::new());
        self.keep_unread.set_value(HashSet::new());
        self.has_more.set(false);
        self.loading.set(false);
        self.error.set(None);
        if let Some(list) = self.list.get_untracked() {
            list.set_scroll_top(0);
        }
        self.load_page(0);
    }

    fn load_more(self) {
        if !self.has_more.get_untracked() || self.loading.get_untracked() {
            return;
        }
        let view = self.view.get_untracked();
        let unread_only = self.unread_only.get_untracked();
        let offset = self.rows.with_untracked(|rows| {
            self.unread.with_untracked(|unread| {
                self.starred
                    .with_untracked(|starred| next_offset(rows, view, unread_only, unread, starred))
            })
        });
        self.load_page(offset);
    }

    fn load_page(self, offset: usize) {
        let generation = self.generation.get_value();
        let view = self.view.get_untracked();
        let unread_only = self.unread_only.get_untracked();
        self.loading.set(true);
        self.api(
            async move |c| c.entries(view, unread_only, offset).await,
            move |page| {
                // Dropped if the view changed meanwhile or the reader is gone.
                if self.generation.try_get_value() == Some(generation) {
                    self.add_page(offset, page);
                }
            },
        );
    }

    fn add_page(self, offset: usize, page: EntryPage) {
        self.loading.set(false);
        let end = offset.saturating_add(page.entries.len());
        self.has_more
            .set(usize::try_from(page.total).is_ok_and(|total| end < total));
        let seen: HashSet<i64> = self
            .rows
            .with_untracked(|rows| rows.iter().map(|r| r.id).collect());
        let fresh: Vec<Entry> = page
            .entries
            .into_iter()
            .filter(|e| !seen.contains(&e.id))
            .collect();
        self.unread.update(|u| {
            u.extend(
                fresh
                    .iter()
                    .filter(|e| e.status == Status::Unread)
                    .map(|e| e.id),
            );
        });
        self.starred.update(|s| {
            s.extend(fresh.iter().filter(|e| e.starred).map(|e| e.id));
        });
        self.rows
            .update(|rows| rows.extend(fresh.into_iter().map(Row::new)));
        // A short first page may not fill the screen: check again.
        request_animation_frame(move || self.check_scroll());
    }

    /// Marks entries read or unread, optimistically.
    fn set_read(self, ids: &[i64], read: bool) {
        let changed: Vec<i64> = self.unread.with_untracked(|u| {
            ids.iter()
                .copied()
                .filter(|id| u.contains(id) == read)
                .collect()
        });
        if changed.is_empty() {
            return;
        }
        self.apply_read(&changed, read);
        self.api(
            async move |c| {
                c.set_read(&changed, read)
                    .await
                    .inspect_err(|_| self.apply_read(&changed, !read))
            },
            drop,
        );
    }

    /// Updates the local read state and unread counts of `ids`.
    fn apply_read(self, ids: &[i64], read: bool) {
        let Some(feed_of) = self.rows.try_with_untracked(|rows| {
            rows.iter()
                .map(|r| (r.id, r.feed_id))
                .collect::<HashMap<i64, i64>>()
        }) else {
            return;
        };
        let delta = if read { -1 } else { 1 };
        self.unreads.update(|u| {
            for feed_id in ids.iter().filter_map(|id| feed_of.get(id)) {
                let count = u.entry(*feed_id).or_default();
                *count = (*count + delta).max(0);
            }
        });
        self.unread.update(|u| set_members(u, ids, !read));
        self.keep_unread
            .update_value(|k| set_members(k, ids, !read));
    }

    fn toggle_star(self, id: i64) {
        let flip = move || {
            self.starred.update(|s| {
                if !s.remove(&id) {
                    s.insert(id);
                }
            });
        };
        flip();
        self.api(
            async move |c| c.toggle_bookmark(id).await.inspect_err(|_| flip()),
            drop,
        );
    }

    /// Marks everything in the current view read, after confirmation.
    /// "Read later" has no such action.
    fn mark_all_read(self) {
        let view = self.view.get_untracked();
        if view == View::Starred {
            return;
        }
        let confirmed = window()
            .confirm_with_message(&format!("Mark all of “{}” as read?", self.view_title(view)))
            .unwrap_or(false);
        if !confirmed {
            return;
        }
        self.api(
            async move |c| c.mark_all_read(view, self.user_id).await,
            move |()| {
                self.unread.set(HashSet::new());
                self.refresh_counters();
            },
        );
    }

    /// Debounced scroll handler.
    fn on_scroll(self) {
        if self.scroll_pending.get_value() {
            return;
        }
        self.scroll_pending.set_value(true);
        set_timeout(
            move || {
                if self.scroll_pending.try_set_value(false).is_none() {
                    self.check_scroll();
                }
            },
            SCROLL_DEBOUNCE,
        );
    }

    /// Marks rows scrolled above the list as read and loads the next page when
    /// the sentinel (placed a bit before the end, see CSS) becomes visible.
    /// Called from timers too, so it bails out if the reader is gone.
    fn check_scroll(self) {
        let Some(list) = self.list.try_get_untracked().flatten() else {
            return;
        };
        let bounds = list.get_bounding_client_rect();
        if let Ok(nodes) = list.query_selector_all(".entry.unread") {
            let passed: Vec<i64> = (0..nodes.length())
                .filter_map(|i| nodes.item(i)?.dyn_into::<web_sys::Element>().ok())
                .filter(|el| el.get_bounding_client_rect().bottom() <= bounds.top())
                .filter_map(|el| el.get_attribute("data-id")?.parse().ok())
                .filter(|id| !self.keep_unread.with_value(|k| k.contains(id)))
                .collect();
            self.set_read(&passed, true);
        }

        if self
            .sentinel
            .get_untracked()
            .is_some_and(|s| s.get_bounding_client_rect().top() <= bounds.bottom())
        {
            self.load_more();
        }
    }

    fn view_title(self, view: View) -> String {
        match view {
            View::All => "All".to_owned(),
            View::Starred => "Read later".to_owned(),
            View::Category(id) => self.categories.with(|cs| {
                cs.iter()
                    .find(|c| c.id == id)
                    .map_or_else(String::new, |c| c.title.clone())
            }),
            View::Feed(id) => self.feeds.with(|fs| {
                fs.iter()
                    .find(|f| f.id == id)
                    .map_or_else(String::new, |f| f.title.clone())
            }),
        }
    }

    fn unread_count(self, view: View) -> Option<i64> {
        self.unreads.with(|u| match view {
            View::All => Some(u.values().sum()),
            View::Starred => None,
            View::Feed(id) => Some(u.get(&id).copied().unwrap_or_default()),
            View::Category(id) => Some(self.feeds.with(|fs| {
                fs.iter()
                    .filter(|f| f.category.id == id)
                    .filter_map(|f| u.get(&f.id))
                    .sum()
            })),
        })
    }

    fn select(self, view: View) {
        self.sidebar_open.set(false);
        if self.view.get_untracked() == view {
            self.reload_entries();
        } else {
            self.view.set(view);
        }
    }
}

/// Every component below `<Reader>` is rendered inside its context.
fn store() -> Store {
    expect_context::<Store>()
}

// -----------------------------------------------------------------------------
// Reader
// -----------------------------------------------------------------------------

#[component]
fn Reader(session: Session, signed_in: RwSignal<Option<Session>>) -> impl IntoView {
    let store = Store::new(session, signed_in);
    provide_context(store);
    provide_context(Icons::new(store.client));

    store.load_sidebar();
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
    let refresh = move |_| {
        store.load_sidebar();
        store.reload_entries();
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
            <button class="icon-btn" title="Refresh" aria-label="Refresh" on:click=refresh>
                {icon(ICON_REFRESH)}
            </button>
        </header>
    }
}

// -----------------------------------------------------------------------------
// Sidebar
// -----------------------------------------------------------------------------

#[component]
fn Sidebar() -> impl IntoView {
    let store = store();
    let theme = expect_context::<RwSignal<Theme>>();
    let expanded = RwSignal::new(HashSet::<i64>::new());

    let groups = move || {
        store.feeds.with(|feeds| {
            let mut by_cat: BTreeMap<i64, Vec<Feed>> = BTreeMap::new();
            for f in feeds {
                by_cat.entry(f.category.id).or_default().push(f.clone());
            }
            store.categories.with(|cats| {
                cats.iter()
                    .map(|c| (c.clone(), by_cat.remove(&c.id).unwrap_or_default()))
                    .collect::<Vec<_>>()
            })
        })
    };

    view! {
        <nav class="sidebar" aria-label="Feeds">
            <div class="brand">
                <img src="icons/icon.svg" alt="" width="24" height="24" />
                <span>"miniflept"</span>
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
        expanded.update(|e| {
            if !e.remove(&id) {
                e.insert(id);
            }
        });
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

#[component]
fn FeedIcon(icon_id: Option<i64>, name: String) -> impl IntoView {
    let icons = expect_context::<Icons>();
    if let Some(id) = icon_id {
        icons.request(id);
    }
    let letter: String = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "•".to_owned(), |c| c.to_uppercase().collect());
    move || match icon_id.and_then(|id| icons.src(id)) {
        Some(data) => view! { <img class="favicon" src=data alt="" /> }.into_any(),
        None => view! { <span class="favicon letter">{letter.clone()}</span> }.into_any(),
    }
}

// -----------------------------------------------------------------------------
// Entry list
// -----------------------------------------------------------------------------

#[component]
fn EntryList() -> impl IntoView {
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

    view! {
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
        </div>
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(ids: &[i64]) -> Vec<Row> {
        ids.iter()
            .map(|&id| Row {
                id,
                title: String::new(),
                url: String::new(),
                feed_id: 1,
                feed_title: String::new(),
                icon_id: None,
                published: None,
            })
            .collect()
    }

    #[test]
    fn next_offset_skips_rows_that_left_the_server_list() {
        let rows = rows(&[1, 2, 3, 4]);
        let unread = HashSet::from([3, 4]);
        let starred = HashSet::from([1]);
        // Unread list: 1 and 2 were read since, the server only has 3 and 4.
        assert_eq!(next_offset(&rows, View::All, true, &unread, &starred), 2);
        // Everything list: reading changes nothing.
        assert_eq!(
            next_offset(&rows, View::Feed(1), false, &unread, &starred),
            4
        );
        // Read later: only 1 is still starred, whatever the unread toggle.
        assert_eq!(
            next_offset(&rows, View::Starred, true, &unread, &starred),
            1
        );
    }
}
