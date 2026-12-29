//! Reader state and the API side effects that change it.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use futures_util::future::try_join3;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use super::model::{Row, next_offset, next_unread_category, set_members, toggle_member};
use crate::api::{ApiError, Category, Client, Entry, EntryPage, Feed, Status, View};
use crate::storage::{self, Session};

/// Debounce before a scroll is examined for read/load-more.
const SCROLL_DEBOUNCE: Duration = Duration::from_millis(150);

/// Wait before reloading after a queued (all feeds or category) Miniflux
/// refresh, so the background fetch has time to land.
const QUEUED_REFRESH_WAIT: Duration = Duration::from_secs(5);

/// Runs an API call in the background, handing its result to `done` and its
/// error to `fail`. Nothing runs once `client`'s owner is gone.
pub fn spawn_api<T: 'static>(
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

/// Everything the reader screen shares, `Copy` so closures can capture it.
/// All of it is created by `<Reader>`, so it lives exactly as long as it.
#[derive(Clone, Copy)]
pub struct Store {
    pub client: StoredValue<Client>,
    user_id: i64,
    signed_in: RwSignal<Option<Session>>,
    /// Miniflux version, once known.
    pub server_version: RwSignal<Option<String>>,
    pub categories: RwSignal<Vec<Category>>,
    pub feeds: RwSignal<Vec<Feed>>,
    /// Unread count per feed id.
    pub unreads: RwSignal<HashMap<i64, i64>>,
    pub view: RwSignal<View>,
    pub unread_only: RwSignal<bool>,
    pub rows: RwSignal<Vec<Row>>,
    /// Ids of listed entries that are unread.
    pub unread: RwSignal<HashSet<i64>>,
    /// Ids of listed entries that are starred.
    pub starred: RwSignal<HashSet<i64>>,
    /// Entries the user explicitly marked unread: scrolling past them must not
    /// mark them read again.
    keep_unread: StoredValue<HashSet<i64>>,
    pub has_more: RwSignal<bool>,
    /// A page of entries is being fetched.
    pub loading: RwSignal<bool>,
    /// A Miniflux refresh is running (the refresh button spins).
    pub refreshing: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub sidebar_open: RwSignal<bool>,
    /// Bumped whenever the list is reset so late pages of an old view are dropped.
    generation: StoredValue<u64>,
    scroll_pending: StoredValue<bool>,
    pub list: NodeRef<html::Main>,
    pub sentinel: NodeRef<html::Div>,
}

impl Store {
    pub fn new(session: Session, signed_in: RwSignal<Option<Session>>) -> Self {
        Self {
            client: StoredValue::new(Client::new(session.auth)),
            user_id: session.user_id,
            signed_in,
            server_version: RwSignal::new(None),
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
            refreshing: RwSignal::new(false),
            error: RwSignal::new(None),
            sidebar_open: RwSignal::new(false),
            generation: StoredValue::new(0),
            scroll_pending: StoredValue::new(false),
            list: NodeRef::new(),
            sentinel: NodeRef::new(),
        }
    }

    // --- API plumbing --------------------------------------------------------

    /// Runs an API call in the background; errors are shown or sign out.
    fn api<T: 'static>(
        self,
        call: impl AsyncFnOnce(Client) -> Result<T, ApiError> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        spawn_api(self.client, call, done, move |e| self.fail(&e));
    }

    /// Shows an API error, or signs out when the credentials were rejected.
    fn fail(self, e: &ApiError) {
        if *e == ApiError::Unauthorized {
            self.logout();
        } else {
            self.error.set(Some(e.to_string()));
        }
    }

    pub fn logout(self) {
        storage::clear_session();
        self.signed_in.set(None);
    }

    // --- Sidebar data --------------------------------------------------------

    /// Fetches the Miniflux version. Purely informative, so errors are ignored
    /// (old Miniflux releases lack the endpoint).
    pub fn load_server_version(self) {
        spawn_api(
            self.client,
            async |c| c.version().await,
            move |v| {
                self.server_version.try_set(Some(v));
            },
            drop,
        );
    }

    pub fn load_sidebar(self) {
        self.api(
            async |c| try_join3(c.categories(), c.feeds(), c.counters()).await,
            move |(mut categories, mut feeds, counters)| {
                categories.sort_by_key(|c| c.title.to_lowercase());
                feeds.sort_by_key(|f| f.title.to_lowercase());
                self.categories.set(categories);
                self.feeds.set(feeds);
                self.unreads.set(counters.unreads);
            },
        );
    }

    /// Reloads the sidebar and the current list from Miniflux's database.
    fn reload_all(self) {
        self.load_sidebar();
        self.reload_entries();
    }

    /// Makes Miniflux fetch the current view's feeds, then reloads. A single
    /// feed is fetched synchronously, so everything reloads right away. All
    /// feeds or a category are queued: after a wait, the sidebar reloads, and
    /// so does the list if it is still the same view, scrolled to the top (a
    /// list the user started reading is left alone). "Read later" just reloads.
    pub fn refresh(self) {
        let view = self.view.get_untracked();
        if view == View::Starred {
            self.reload_all();
            return;
        }
        if self.refreshing.get_untracked() {
            return;
        }
        self.refreshing.set(true);
        let after_fetch = move || {
            if self.refreshing.try_set(false).is_some() {
                return; // The reader is gone.
            }
            let at_top = self
                .list
                .get_untracked()
                .is_none_or(|l| l.scroll_top() <= 0);
            self.load_sidebar();
            if self.view.get_untracked() == view && at_top {
                self.reload_entries();
            }
        };
        spawn_api(
            self.client,
            async move |c| c.refresh(view).await,
            move |()| match view {
                View::Feed(_) => {
                    self.refreshing.set(false);
                    self.reload_all();
                }
                View::All | View::Category(_) | View::Starred => {
                    set_timeout(after_fetch, QUEUED_REFRESH_WAIT);
                }
            },
            move |e| {
                self.refreshing.set(false);
                self.fail(&e);
            },
        );
    }

    // --- Entry list ------------------------------------------------------------

    /// Clears the list and loads the first page of the current view.
    pub fn reload_entries(self) {
        self.generation.update_value(|g| *g = g.wrapping_add(1));
        self.rows.set(Vec::new());
        self.unread.set(HashSet::new());
        self.starred.set(HashSet::new());
        self.keep_unread.set_value(HashSet::new());
        self.has_more.set(false);
        self.error.set(None);
        if let Some(list) = self.list.get_untracked() {
            list.set_scroll_top(0);
        }
        self.load_page(0);
    }

    pub fn load_more(self) {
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
        // Results of an older view, or of a reader that is gone, are dropped.
        let current = move || self.generation.try_get_value() == Some(generation);
        self.loading.set(true);
        spawn_api(
            self.client,
            async move |c| c.entries(view, unread_only, offset).await,
            move |page| {
                if current() {
                    self.loading.set(false);
                    self.add_page(offset, page);
                }
            },
            move |e| {
                if current() {
                    self.loading.set(false);
                    self.fail(&e);
                }
            },
        );
    }

    fn add_page(self, offset: usize, page: EntryPage) {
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
            .update(|rows| rows.extend(fresh.into_iter().map(Row::from)));
        // A short first page may not fill the screen: check again.
        request_animation_frame(move || self.check_scroll());
    }

    // --- Entry actions ---------------------------------------------------------

    /// Marks entries read or unread, optimistically.
    pub fn set_read(self, ids: &[i64], read: bool) {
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

    pub fn toggle_star(self, id: i64) {
        let flip = move || self.starred.update(|s| toggle_member(s, id));
        flip();
        self.api(
            async move |c| c.toggle_bookmark(id).await.inspect_err(|_| flip()),
            drop,
        );
    }

    /// Marks everything in the current view read, after confirmation.
    /// "Read later" has no such action. A category or feed then gives way to
    /// the next category with unread entries.
    pub fn mark_all_read(self) {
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
                self.api(
                    async |c| c.counters().await,
                    move |c| {
                        self.unreads.set(c.unreads);
                        // Unless the user moved on in the meantime.
                        if self.view.get_untracked() == view
                            && let Some(next) = self.next_section()
                        {
                            self.select(next);
                        }
                    },
                );
            },
        );
    }

    // --- Scrolling -------------------------------------------------------------

    /// Debounced scroll handler.
    pub fn on_scroll(self) {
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
                // Rows are in document order: stop at the first one still visible.
                .take_while(|el| el.get_bounding_client_rect().bottom() <= bounds.top())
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

    // --- Navigation and derived values -------------------------------------------

    pub fn select(self, view: View) {
        self.sidebar_open.set(false);
        if self.view.get_untracked() == view {
            self.reload_entries();
        } else {
            self.view.set(view);
        }
    }

    /// Where to go once the current category or feed has nothing unread left:
    /// the next category that does. `None` while there is something to read,
    /// or nowhere to go.
    pub fn next_section(self) -> Option<View> {
        let view = self.view.get();
        if self.unread_count(view) != Some(0) {
            return None;
        }
        self.feeds
            .with(|feeds| {
                let current = match view {
                    View::Category(id) => id,
                    View::Feed(id) => feeds.iter().find(|f| f.id == id)?.category.id,
                    View::All | View::Starred => return None,
                };
                self.categories.with(|cats| {
                    self.unreads
                        .with(|u| next_unread_category(cats, feeds, u, current))
                })
            })
            .map(View::Category)
    }

    pub fn view_title(self, view: View) -> String {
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

    pub fn unread_count(self, view: View) -> Option<i64> {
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
}

/// Every component below `<Reader>` is rendered inside its context.
pub fn store() -> Store {
    expect_context::<Store>()
}
