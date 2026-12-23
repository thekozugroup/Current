//! What the posts were about, who wrote them and what those people think.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::{
    conversation::{Received, received},
    doubt::many,
    index::{Index, View},
    stats::{average, count, share},
    types::{ThemeResult, Themes},
};
use crate::model::Post;

pub(super) fn themes(index: &Index<'_>, views: &[View<'_>]) -> Themes {
    let data = index.data;
    if data.themes.is_empty() {
        return Themes::default();
    }
    let sorted = || (data.posts.iter()).filter(|post| !data.unsorted_posts.contains(&post.id));
    let writers: HashSet<&str> = sorted().map(|post| post.agent_id.as_str()).collect();
    let engagement = received(data);
    let stances: HashMap<&str, f64> = views
        .iter()
        .filter_map(|view| Some((view.agent.id.as_str(), view.state.stance?)))
        .collect();
    let mut items: Vec<ThemeResult> = data
        .themes
        .iter()
        .filter_map(|theme| {
            let mut posts: Vec<&Post> = data
                .posts
                .iter()
                .filter(|post| post.theme_id.as_ref() == Some(&theme.id))
                .collect();
            if posts.is_empty() {
                return None;
            }
            // In a fixed order, because the last digit of a sum depends on it.
            let authors: BTreeSet<&str> = posts.iter().map(|p| p.agent_id.as_str()).collect();
            let leans: Vec<f64> = (authors.iter())
                .filter_map(|id| stances.get(id).copied())
                .collect();
            let moods: Vec<f64> = (posts.iter())
                .filter_map(|post| index.at(&post.agent_id, post.round)?.sentiment)
                .collect();
            let few = |known: usize, all: usize| many(count(all - known), count(all));
            let total = posts.len();
            // Most engaged first, then the fuller post, then the earlier one.
            posts.sort_by(|a, b| {
                let score = |p: &Post| engagement.get(p.id.as_str()).map_or(0.0, Received::score);
                score(b)
                    .total_cmp(&score(a))
                    .then(b.content.len().min(240).cmp(&a.content.len().min(240)))
                    .then(a.seq.cmp(&b.seq))
            });
            let mut quoted = HashSet::new();
            let quotes = posts
                .iter()
                .filter(|post| quoted.insert(post.agent_id.as_str()))
                .take(3)
                .map(|post| index.quote(post))
                .collect();
            Some(ThemeResult {
                id: theme.id.clone(),
                title: theme.title.clone(),
                summary: theme.summary.clone(),
                authors: share(authors.len(), writers.len()),
                posts: count(total),
                lean: average(leans.iter().copied(), 4),
                lean_in_doubt: few(leans.len(), authors.len()),
                sentiment: average(moods.iter().copied(), 4),
                sentiment_in_doubt: few(moods.len(), total),
                quotes,
            })
        })
        .collect();
    items.sort_by(|a, b| {
        (b.authors.count, b.posts)
            .cmp(&(a.authors.count, a.posts))
            .then_with(|| a.title.cmp(&b.title))
    });
    Themes {
        items,
        other_posts: Some(count(
            sorted().filter(|post| post.theme_id.is_none()).count(),
        )),
        unsorted_posts: count(data.unsorted_posts.len()),
    }
}
