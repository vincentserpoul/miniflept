//! Minimal Miniflux v1 API client.
//!
//! Requests go to the same origin (`/v1/...`): in production the app is served
//! from a subpath of the Miniflux domain, and in development `trunk serve`
//! proxies them (see the `serve` recipe in the Justfile).

use std::collections::HashMap;
use std::fmt;

use gloo_net::http::{Request, RequestBuilder};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Number of entries fetched per page.
pub const PAGE_SIZE: usize = 50;

/// How the client authenticates against Miniflux.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Auth {
    /// API token, sent as `X-Auth-Token`.
    Token(String),
    /// Base64-encoded `user:password`, sent as HTTP Basic auth.
    Basic(String),
}

impl Auth {
    /// Encodes `user:password` for HTTP Basic auth with the browser's `btoa`.
    /// Returns `None` for characters `btoa` cannot encode.
    pub fn basic(user: &str, password: &str) -> Option<Self> {
        web_sys::window()?
            .btoa(&format!("{user}:{password}"))
            .ok()
            .map(Self::Basic)
    }
}

/// What went wrong talking to Miniflux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    /// Credentials were rejected (HTTP 401/403).
    Unauthorized,
    /// Any other non-success HTTP status.
    Http(u16, String),
    /// The request never completed.
    Network(String),
    /// The response body was not what we expected.
    Decode(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("Invalid credentials"),
            Self::Http(code, msg) if msg.is_empty() => {
                write!(f, "Miniflux answered HTTP {code}")
            }
            Self::Http(code, msg) => write!(f, "Miniflux answered HTTP {code}: {msg}"),
            Self::Network(msg) => write!(f, "Cannot reach Miniflux: {msg}"),
            Self::Decode(msg) => write!(f, "Unexpected answer from Miniflux: {msg}"),
        }
    }
}

/// Which entries the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    /// Every feed.
    #[default]
    All,
    /// Bookmarked ("starred") entries, shown as "Read later".
    Starred,
    /// One category.
    Category(i64),
    /// One feed.
    Feed(i64),
}

/// `GET /v1/me`
#[derive(Clone, Debug, Deserialize)]
pub struct Me {
    pub id: i64,
}

/// `GET /v1/version`
#[derive(Clone, Debug, Deserialize)]
struct Version {
    version: String,
}

/// `GET /v1/categories`
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Category {
    pub id: i64,
    pub title: String,
}

/// Reference to a feed's icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct IconRef {
    pub icon_id: i64,
}

/// Miniflux reports a feed without an icon as `icon_id: 0`: treat it as none.
fn icon_ref<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<IconRef>, D::Error> {
    Ok(Option::<IconRef>::deserialize(d)?.filter(|i| i.icon_id > 0))
}

/// `GET /v1/feeds`
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Feed {
    pub id: i64,
    pub title: String,
    pub category: Category,
    #[serde(default, deserialize_with = "icon_ref")]
    pub icon: Option<IconRef>,
}

/// Feed as embedded in an entry.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct EntryFeed {
    pub id: i64,
    pub title: String,
    #[serde(default, deserialize_with = "icon_ref")]
    pub icon: Option<IconRef>,
}

/// Read state of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unread,
    Read,
    Removed,
}

/// One article.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub id: i64,
    pub title: String,
    pub url: String,
    /// Discussion page (Hacker News, Lobsters…); empty when the feed has none.
    #[serde(default)]
    pub comments_url: String,
    /// Empty when the feed names no author.
    #[serde(default)]
    pub author: String,
    /// Estimated minutes; 0 when Miniflux does not compute it.
    #[serde(default)]
    pub reading_time: i64,
    pub published_at: String,
    pub status: Status,
    pub starred: bool,
    pub feed: EntryFeed,
}

/// `GET /v1/entries` and friends.
#[derive(Clone, Debug, Deserialize)]
pub struct EntryPage {
    pub total: i64,
    pub entries: Vec<Entry>,
}

/// `GET /v1/feeds/counters`
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Counters {
    #[serde(default)]
    pub unreads: HashMap<i64, i64>,
}

/// `GET /v1/icons/{id}`
#[derive(Clone, Debug, Deserialize)]
struct Icon {
    data: String,
}

/// Builds the request path listing a page of entries for `view`.
///
/// "Read later" ignores `unread_only`: a saved article stays listed once read.
///
/// Newest arrival first (`order=id`), not newest publication: Hacker News dates
/// a story by its submission, so one reaching the front page hours later would
/// land far down the list, below entries already seen.
pub fn entries_path(view: View, unread_only: bool, offset: usize) -> String {
    let base = match view {
        View::All | View::Starred => "/v1/entries".to_owned(),
        View::Category(id) => format!("/v1/categories/{id}/entries"),
        View::Feed(id) => format!("/v1/feeds/{id}/entries"),
    };
    let status = if unread_only && view != View::Starred {
        "status=unread"
    } else {
        "status=unread&status=read"
    };
    let starred = if view == View::Starred {
        "&starred=true"
    } else {
        ""
    };
    format!("{base}?{status}{starred}&order=id&direction=desc&limit={PAGE_SIZE}&offset={offset}")
}

/// Path marking everything in `view` read; "Read later" has no such endpoint.
pub fn mark_all_read_path(view: View, user_id: i64) -> Option<String> {
    match view {
        View::All => Some(format!("/v1/users/{user_id}/mark-all-as-read")),
        View::Category(id) => Some(format!("/v1/categories/{id}/mark-all-as-read")),
        View::Feed(id) => Some(format!("/v1/feeds/{id}/mark-all-as-read")),
        View::Starred => None,
    }
}

/// Path asking Miniflux to fetch the feeds of `view`; none for "Read later".
pub fn refresh_path(view: View) -> Option<String> {
    match view {
        View::All => Some("/v1/feeds/refresh".to_owned()),
        View::Category(id) => Some(format!("/v1/categories/{id}/refresh")),
        View::Feed(id) => Some(format!("/v1/feeds/{id}/refresh")),
        View::Starred => None,
    }
}

/// Turns the `data` field of a Miniflux icon into a usable `src`.
pub fn icon_src(data: &str) -> String {
    if data.starts_with("data:") {
        data.to_owned()
    } else {
        format!("data:{data}")
    }
}

#[derive(Clone, Copy)]
enum Method {
    Get,
    Put,
}

/// Authenticated Miniflux client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    auth: Auth,
}

impl Client {
    pub const fn new(auth: Auth) -> Self {
        Self { auth }
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let builder = match method {
            Method::Get => Request::get(path),
            Method::Put => Request::put(path),
        };
        match &self.auth {
            Auth::Token(token) => builder.header("X-Auth-Token", token),
            Auth::Basic(creds) => builder.header("Authorization", &format!("Basic {creds}")),
        }
    }

    async fn send(request: Request) -> Result<gloo_net::http::Response, ApiError> {
        let response = request
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        match response.status() {
            200..=299 => Ok(response),
            401 | 403 => Err(ApiError::Unauthorized),
            status => {
                let body = response.text().await.unwrap_or_default();
                let msg = serde_json::from_str::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("error_message")?.as_str().map(str::to_owned))
                    .unwrap_or_default();
                Err(ApiError::Http(status, msg))
            }
        }
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let request = self
            .request(Method::Get, path)
            .build()
            .map_err(|e| ApiError::Network(e.to_string()))?;
        Self::send(request)
            .await?
            .json()
            .await
            .map_err(|e| ApiError::Decode(e.to_string()))
    }

    async fn put(&self, path: &str, body: Option<&serde_json::Value>) -> Result<(), ApiError> {
        let builder = self.request(Method::Put, path);
        let request = match body {
            Some(body) => builder.json(body),
            None => builder.build(),
        }
        .map_err(|e| ApiError::Network(e.to_string()))?;
        Self::send(request).await.map(drop)
    }

    pub async fn me(&self) -> Result<Me, ApiError> {
        self.get("/v1/me").await
    }

    /// Version of the Miniflux server.
    pub async fn version(&self) -> Result<String, ApiError> {
        let version: Version = self.get("/v1/version").await?;
        Ok(version.version)
    }

    pub async fn categories(&self) -> Result<Vec<Category>, ApiError> {
        self.get("/v1/categories").await
    }

    pub async fn feeds(&self) -> Result<Vec<Feed>, ApiError> {
        self.get("/v1/feeds").await
    }

    pub async fn counters(&self) -> Result<Counters, ApiError> {
        self.get("/v1/feeds/counters").await
    }

    pub async fn entries(
        &self,
        view: View,
        unread_only: bool,
        offset: usize,
    ) -> Result<EntryPage, ApiError> {
        self.get(&entries_path(view, unread_only, offset)).await
    }

    pub async fn icon(&self, icon_id: i64) -> Result<String, ApiError> {
        let icon: Icon = self.get(&format!("/v1/icons/{icon_id}")).await?;
        Ok(icon_src(&icon.data))
    }

    pub async fn set_read(&self, ids: &[i64], read: bool) -> Result<(), ApiError> {
        let status = if read { "read" } else { "unread" };
        let body = serde_json::json!({ "entry_ids": ids, "status": status });
        self.put("/v1/entries", Some(&body)).await
    }

    pub async fn toggle_bookmark(&self, id: i64) -> Result<(), ApiError> {
        self.put(&format!("/v1/entries/{id}/bookmark"), None).await
    }

    /// Marks everything in `view` as read.
    pub async fn mark_all_read(&self, view: View, user_id: i64) -> Result<(), ApiError> {
        self.put_view(mark_all_read_path(view, user_id)).await
    }

    /// Makes Miniflux fetch the feeds of `view` now. A single feed is fetched
    /// before the call returns; all feeds or a category are only queued.
    pub async fn refresh(&self, view: View) -> Result<(), ApiError> {
        self.put_view(refresh_path(view)).await
    }

    /// `PUT`s a per-view action; no path ("Read later") means nothing to do.
    async fn put_view(&self, path: Option<String>) -> Result<(), ApiError> {
        match path {
            Some(path) => self.put(&path, None).await,
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_path_per_view() {
        assert_eq!(
            entries_path(View::All, true, 0),
            "/v1/entries?status=unread&order=id&direction=desc&limit=50&offset=0"
        );
        assert_eq!(
            entries_path(View::Feed(7), false, 50),
            "/v1/feeds/7/entries?status=unread&status=read&order=id&direction=desc&limit=50&offset=50"
        );
        assert_eq!(
            entries_path(View::Category(3), true, 0),
            "/v1/categories/3/entries?status=unread&order=id&direction=desc&limit=50&offset=0"
        );
    }

    #[test]
    fn starred_ignores_unread_only() {
        assert_eq!(
            entries_path(View::Starred, true, 0),
            "/v1/entries?status=unread&status=read&starred=true&order=id&direction=desc&limit=50&offset=0"
        );
    }

    #[test]
    fn mark_all_read_path_per_view() {
        assert_eq!(
            mark_all_read_path(View::All, 5).as_deref(),
            Some("/v1/users/5/mark-all-as-read")
        );
        assert_eq!(
            mark_all_read_path(View::Feed(7), 5).as_deref(),
            Some("/v1/feeds/7/mark-all-as-read")
        );
        assert_eq!(mark_all_read_path(View::Starred, 5), None);
    }

    #[test]
    fn refresh_path_per_view() {
        assert_eq!(
            refresh_path(View::All).as_deref(),
            Some("/v1/feeds/refresh")
        );
        assert_eq!(
            refresh_path(View::Category(3)).as_deref(),
            Some("/v1/categories/3/refresh")
        );
        assert_eq!(
            refresh_path(View::Feed(7)).as_deref(),
            Some("/v1/feeds/7/refresh")
        );
        assert_eq!(refresh_path(View::Starred), None);
    }

    #[test]
    fn icon_src_adds_data_scheme() {
        assert_eq!(
            icon_src("image/png;base64,AAA"),
            "data:image/png;base64,AAA"
        );
        assert_eq!(
            icon_src("data:image/png;base64,AAA"),
            "data:image/png;base64,AAA"
        );
    }

    #[test]
    fn decodes_entry_page() {
        let json = r#"{"total":1,"entries":[{"id":42,"user_id":1,"feed_id":7,
            "status":"unread","hash":"x","title":"Hello","url":"https://e.x/a",
            "comments_url":"","published_at":"2026-12-01T10:00:00Z",
            "created_at":"2026-12-01T10:00:00Z","content":"","author":"",
            "starred":false,"reading_time":1,"enclosures":null,
            "feed":{"id":7,"title":"Example","site_url":"https://e.x",
            "icon":{"feed_id":7,"icon_id":3}}}]}"#;
        let page: EntryPage = serde_json::from_str(json).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.entries[0].status, Status::Unread);
        assert_eq!(page.entries[0].feed.icon, Some(IconRef { icon_id: 3 }));
        assert_eq!(page.entries[0].comments_url, "");
        assert_eq!(page.entries[0].reading_time, 1);
    }

    #[test]
    fn decodes_counters_with_string_keys() {
        let counters: Counters =
            serde_json::from_str(r#"{"reads":{"1":2},"unreads":{"7":5}}"#).unwrap();
        assert_eq!(counters.unreads.get(&7), Some(&5));
    }

    #[test]
    fn decodes_feed_without_icon() {
        let feed: Feed = serde_json::from_str(
            r#"{"id":1,"title":"F","category":{"id":2,"title":"C","user_id":1},"icon":null}"#,
        )
        .unwrap();
        assert_eq!(feed.icon, None);
        assert_eq!(feed.category.id, 2);
    }

    #[test]
    fn icon_id_zero_means_no_icon() {
        let feed: EntryFeed =
            serde_json::from_str(r#"{"id":1,"title":"F","icon":{"feed_id":1,"icon_id":0}}"#)
                .unwrap();
        assert_eq!(feed.icon, None);
    }
}
