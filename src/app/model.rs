//! Plain data and pure functions behind the reader: no signals, no DOM, so
//! everything here is unit-tested natively.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::api::{Category, Entry, Feed, View};
use crate::time;

/// One line of the title list. Plain data: its read/starred state lives in
/// the `Store` sets, so no reactive value outlives the reader.
#[derive(Clone, Debug)]
pub struct Row {
    pub id: i64,
    pub title: String,
    pub url: String,
    /// Discussion page, when the feed links one distinct from the article.
    pub comments_url: Option<String>,
    /// "(author · N min)" shown after the title, when either is known.
    pub byline: Option<String>,
    pub feed_id: i64,
    pub feed_title: String,
    pub icon_id: Option<i64>,
    pub published: Option<i64>,
}

impl From<Entry> for Row {
    fn from(e: Entry) -> Self {
        let title = if e.title.trim().is_empty() {
            e.url.clone()
        } else {
            e.title
        };
        Self {
            id: e.id,
            title,
            published: time::parse_rfc3339(&e.published_at),
            comments_url: comments_link(e.comments_url, &e.url),
            byline: byline(&e.author, e.reading_time),
            url: e.url,
            feed_id: e.feed.id,
            feed_title: e.feed.title,
            icon_id: e.feed.icon.map(|i| i.icon_id),
        }
    }
}

/// The comments page, unless it is missing or just the article again.
fn comments_link(comments_url: String, url: &str) -> Option<String> {
    Some(comments_url).filter(|c| !c.trim().is_empty() && c != url)
}

/// "(author · N min)", either part left out when unknown.
fn byline(author: &str, reading_time: i64) -> Option<String> {
    let author = author.trim();
    let minutes = (reading_time > 0).then(|| format!("{reading_time} min"));
    let text = match (author.is_empty(), minutes) {
        (true, None) => return None,
        (true, Some(m)) => m,
        (false, None) => author.to_owned(),
        (false, Some(m)) => format!("{author} · {m}"),
    };
    Some(format!("({text})"))
}

/// Server-side offset of the next page: the loaded rows the server still
/// lists for `view`. Rows read while listing unread, or unstarred in "Read
/// later", have left the server's list; counting them would skip entries.
pub fn next_offset(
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

/// Each category (in `categories` order) with its feeds (in `feeds` order).
pub fn group_by_category(categories: &[Category], feeds: &[Feed]) -> Vec<(Category, Vec<Feed>)> {
    let mut by_cat: BTreeMap<i64, Vec<Feed>> = BTreeMap::new();
    for f in feeds {
        by_cat.entry(f.category.id).or_default().push(f.clone());
    }
    categories
        .iter()
        .map(|c| (c.clone(), by_cat.remove(&c.id).unwrap_or_default()))
        .collect()
}

/// The feeds of `category` with unread entries and their count, most unread
/// first; equal counts keep the order of `feeds`.
pub fn category_sources(
    feeds: &[Feed],
    unreads: &HashMap<i64, i64>,
    category: i64,
) -> Vec<(Feed, i64)> {
    let mut sources: Vec<(Feed, i64)> = feeds
        .iter()
        .filter(|f| f.category.id == category)
        .filter_map(|f| {
            unreads
                .get(&f.id)
                .filter(|n| **n > 0)
                .map(|n| (f.clone(), *n))
        })
        .collect();
    sources.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    sources
}

/// The first category with unread entries, looking from `current` onwards in
/// `categories` order and wrapping around.
pub fn next_unread_category(
    categories: &[Category],
    feeds: &[Feed],
    unreads: &HashMap<i64, i64>,
    current: i64,
) -> Option<i64> {
    let start = categories.iter().position(|c| c.id == current)?;
    let has_unread = |id: i64| {
        feeds
            .iter()
            .any(|f| f.category.id == id && unreads.get(&f.id).is_some_and(|n| *n > 0))
    };
    categories
        .iter()
        .cycle()
        .skip(start)
        .take(categories.len())
        .map(|c| c.id)
        .find(|id| has_unread(*id))
}

/// Adds `ids` to `set`, or removes them from it.
pub fn set_members(set: &mut HashSet<i64>, ids: &[i64], member: bool) {
    for id in ids {
        if member {
            set.insert(*id);
        } else {
            set.remove(id);
        }
    }
}

/// Adds `id` to `set` if absent, removes it otherwise.
pub fn toggle_member(set: &mut HashSet<i64>, id: i64) {
    if !set.remove(&id) {
        set.insert(id);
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
                comments_url: None,
                byline: None,
                feed_id: 1,
                feed_title: String::new(),
                icon_id: None,
                published: None,
            })
            .collect()
    }

    fn category(id: i64) -> Category {
        Category {
            id,
            title: format!("C{id}"),
        }
    }

    fn feed(id: i64, category_id: i64) -> Feed {
        Feed {
            id,
            title: format!("F{id}"),
            category: category(category_id),
            icon: None,
        }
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

    #[test]
    fn byline_parts() {
        assert_eq!(
            byline("EA Morbihan", 3).as_deref(),
            Some("(EA Morbihan · 3 min)")
        );
        assert_eq!(byline(" ", 2).as_deref(), Some("(2 min)"));
        assert_eq!(byline("Jo", 0).as_deref(), Some("(Jo)"));
        assert_eq!(byline("", 0), None);
    }

    #[test]
    fn comments_link_skips_empty_and_self_links() {
        let url = "https://e.x/a";
        assert_eq!(comments_link(String::new(), url), None);
        assert_eq!(comments_link(url.to_owned(), url), None);
        assert_eq!(
            comments_link("https://news.ycombinator.com/item?id=1".to_owned(), url).as_deref(),
            Some("https://news.ycombinator.com/item?id=1")
        );
    }

    #[test]
    fn groups_feeds_under_their_category() {
        let groups = group_by_category(
            &[category(2), category(1)],
            &[feed(10, 1), feed(20, 2), feed(11, 1)],
        );
        let ids: Vec<(i64, Vec<i64>)> = groups
            .iter()
            .map(|(c, fs)| (c.id, fs.iter().map(|f| f.id).collect()))
            .collect();
        assert_eq!(ids, vec![(2, vec![20]), (1, vec![10, 11])]);
    }

    #[test]
    fn category_sources_most_unread_first() {
        let feeds = [feed(1, 7), feed(2, 7), feed(3, 7), feed(4, 8)];
        let unreads = HashMap::from([(1, 2), (2, 5), (3, 0), (4, 9)]);
        let sources: Vec<(i64, i64)> = category_sources(&feeds, &unreads, 7)
            .into_iter()
            .map(|(f, n)| (f.id, n))
            .collect();
        assert_eq!(sources, vec![(2, 5), (1, 2)]);
    }

    #[test]
    fn next_unread_category_skips_empty_and_wraps() {
        let categories = [category(1), category(2), category(3)];
        let feeds = [feed(10, 1), feed(20, 2), feed(30, 3)];
        let next = |unreads: &[(i64, i64)], current| {
            let unreads = unreads.iter().copied().collect();
            next_unread_category(&categories, &feeds, &unreads, current)
        };
        assert_eq!(next(&[(10, 0), (20, 0), (30, 4)], 1), Some(3));
        assert_eq!(next(&[(10, 2), (30, 0)], 3), Some(1));
        // A finished feed leads to the rest of its own category first.
        assert_eq!(next(&[(20, 1), (30, 4)], 2), Some(2));
        assert_eq!(next(&[], 1), None);
        assert_eq!(next(&[(10, 2)], 9), None);
    }

    #[test]
    fn set_helpers() {
        let mut set = HashSet::from([1]);
        set_members(&mut set, &[2, 3], true);
        set_members(&mut set, &[1], false);
        toggle_member(&mut set, 3);
        toggle_member(&mut set, 4);
        assert_eq!(set, HashSet::from([2, 4]));
    }
}
