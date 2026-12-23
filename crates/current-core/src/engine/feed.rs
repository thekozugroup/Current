//! What an agent reads in a round.

use std::collections::{HashMap, HashSet};

use crate::{metrics::Received, model::Post, util::Rng};

/// Posts in a feed.
pub(super) const FEED: usize = 8;
const PER_AUTHOR: usize = 2;

/// The state of the conversation at the start of a round.
pub(super) struct Conversation<'a> {
    /// Every earlier post, oldest first.
    pub posts: &'a [Post],
    pub received: HashMap<&'a str, Received>,
    pub round: u32,
}

/// Who is reading.
pub(super) struct Reader<'a> {
    pub id: &'a str,
    pub follows: &'a HashSet<String>,
    /// Posts shown to this agent before.
    pub seen: &'a HashSet<String>,
}

/// Picks up to eight posts: replies to the reader, people they follow, one that others
/// engaged with, and two from people they do not follow. When none of those are new, older
/// ones come back, so opinions from outside their circle always get through. The order is
/// random.
pub(super) fn build<'a>(
    talk: &Conversation<'a>,
    reader: &Reader<'_>,
    rng: &mut Rng,
) -> Vec<&'a Post> {
    let (mut again, mut pool): (Vec<&Post>, Vec<&Post>) = talk
        .posts
        .iter()
        .filter(|post| post.agent_id != reader.id)
        .partition(|post| reader.seen.contains(&post.id));
    rng.shuffle(&mut again);
    if pool.len() < FEED {
        // Better to see something twice than an empty feed.
        let missing = FEED - pool.len();
        pool.extend(again.iter().copied().take(missing));
    }
    // Shuffled first, so every sort below breaks ties at random.
    rng.shuffle(&mut pool);

    let mine: HashSet<&str> = talk
        .posts
        .iter()
        .filter(|post| post.agent_id == reader.id)
        .map(|post| post.id.as_str())
        .collect();
    let mut newest = pool.clone();
    newest.sort_by_key(|post| std::cmp::Reverse(post.round));
    let mut hottest = pool.clone();
    hottest.sort_by(|a, b| heat(talk, b).total_cmp(&heat(talk, a)));

    let mut feed = Picker::default();
    feed.take(&newest, 2, |post| {
        post.parent_id
            .as_deref()
            .is_some_and(|id| mine.contains(id))
    });
    feed.take(&newest, 3, |post| reader.follows.contains(&post.agent_id));
    feed.take(&hottest, 1, |_| true);
    let outsiders = feed.take(&pool, 2, |post| !reader.follows.contains(&post.agent_id));
    feed.take(&again, 2 - outsiders, |post| {
        !reader.follows.contains(&post.agent_id)
    });
    let missing = FEED - feed.posts.len();
    feed.take(&pool, missing, |_| true);
    let mut posts = feed.posts;
    rng.shuffle(&mut posts);
    posts
}

fn heat(talk: &Conversation<'_>, post: &Post) -> f64 {
    let got = talk
        .received
        .get(post.id.as_str())
        .copied()
        .unwrap_or_default();
    let engagement = f64::from(2 * got.replies + got.agrees + got.disagrees);
    let age = f64::from(talk.round.saturating_sub(post.round));
    engagement.ln_1p() - 0.5 * age
}

#[derive(Default)]
struct Picker<'a> {
    posts: Vec<&'a Post>,
    authors: HashMap<&'a str, usize>,
}

impl<'a> Picker<'a> {
    fn take(&mut self, from: &[&'a Post], limit: usize, fits: impl Fn(&Post) -> bool) -> usize {
        let mut taken = 0;
        for &post in from {
            if taken == limit {
                break;
            }
            let from_author = self
                .authors
                .get(post.agent_id.as_str())
                .copied()
                .unwrap_or(0);
            if from_author >= PER_AUTHOR
                || self.posts.iter().any(|p| p.id == post.id)
                || !fits(post)
            {
                continue;
            }
            self.posts.push(post);
            self.authors.insert(&post.agent_id, from_author + 1);
            taken += 1;
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PostKind;

    fn post(seq: u32, author: &str, round: u32, parent: Option<&str>) -> Post {
        Post {
            id: format!("p{seq}"),
            seq,
            round,
            agent_id: author.to_owned(),
            kind: if parent.is_some() {
                PostKind::Reply
            } else {
                PostKind::Post
            },
            parent_id: parent.map(str::to_owned),
            content: format!("Post {seq}"),
            theme_id: None,
        }
    }

    fn feed(posts: &[Post], follows: &[&str], seen: &[&str], seed: u64) -> Vec<String> {
        let talk = Conversation {
            posts,
            received: HashMap::new(),
            round: 2,
        };
        let follows = follows.iter().map(|s| (*s).to_owned()).collect();
        let seen = seen.iter().map(|s| (*s).to_owned()).collect();
        let reader = Reader {
            id: "me",
            follows: &follows,
            seen: &seen,
        };
        build(&talk, &reader, &mut Rng::new(seed, &[]))
            .into_iter()
            .map(|post| post.id.clone())
            .collect()
    }

    #[test]
    fn mixes_replies_followed_and_outside_voices() {
        let mut posts = vec![post(1, "me", 0, None), post(2, "x", 1, Some("p1"))];
        for i in 0..20 {
            posts.push(post(10 + i, if i < 10 { "friend" } else { "f2" }, 1, None));
        }
        for i in 0..20 {
            posts.push(post(40 + i, &format!("s{i}"), 0, None));
        }
        for seed in 0..20 {
            let ids = feed(&posts, &["friend", "f2"], &[], seed);
            assert_eq!(ids.len(), FEED);
            assert!(
                ids.contains(&"p2".to_owned()),
                "a reply to me is always shown"
            );
            assert!(!ids.contains(&"p1".to_owned()), "never my own post");
            let number = |id: &String| id[1..].parse::<u32>().unwrap();
            assert!(ids.iter().filter(|id| number(id) >= 40).count() >= 2);
            let friend = ids
                .iter()
                .filter(|id| (10..20).contains(&number(id)))
                .count();
            assert!(friend <= PER_AUTHOR);
        }
        assert_eq!(feed(&posts, &[], &[], 3), feed(&posts, &[], &[], 3));
    }

    fn number(id: &str) -> u32 {
        id[1..].parse().unwrap()
    }

    #[test]
    fn outsiders_get_two_places_whatever_else_is_new() {
        // 60 new posts by people the reader follows, against three by strangers. Filling
        // up at random would leave the strangers out most of the time.
        let friends: Vec<String> = (0..30).map(|i| format!("f{i}")).collect();
        let mut posts: Vec<Post> = (0..60)
            .map(|i| post(100 + i, &friends[i as usize % 30], 1, None))
            .collect();
        posts.extend((0..3).map(|i| post(i, &format!("s{i}"), 1, None)));
        let follows: Vec<&str> = friends.iter().map(String::as_str).collect();
        for seed in 0..50 {
            let ids = feed(&posts, &follows, &[], seed);
            assert_eq!(ids.len(), FEED);
            let outside = ids.iter().filter(|id| number(id) < 100).count();
            assert!(outside >= 2, "seed {seed}: {ids:?}");
        }
    }

    #[test]
    fn older_outsiders_come_back_when_only_followed_people_wrote() {
        let mut posts: Vec<Post> = (0..8).map(|i| post(100 + i, "friend", 1, None)).collect();
        posts.extend((0..8).map(|i| post(200 + i, &format!("f{i}"), 1, None)));
        posts.extend((0..4).map(|i| post(i, &format!("s{i}"), 0, None)));
        let follows = ["friend", "f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7"];
        for seed in 0..50 {
            let ids = feed(&posts, &follows, &["p0", "p1", "p2", "p3"], seed);
            assert_eq!(ids.len(), FEED);
            assert_eq!(
                ids.iter().filter(|id| number(id) < 100).count(),
                2,
                "{ids:?}"
            );
        }
    }

    #[test]
    fn no_one_takes_more_than_two_places() {
        let mut posts: Vec<Post> = (0..40).map(|i| post(i, "loud", 1, None)).collect();
        posts.extend((40..50).map(|i| post(i, &format!("s{i}"), 1, None)));
        for seed in 0..50 {
            let ids = feed(&posts, &["loud"], &[], seed);
            let loud = ids.iter().filter(|id| number(id) < 40).count();
            assert_eq!((ids.len(), loud), (8, 2), "{ids:?}");
        }
    }

    #[test]
    fn seen_posts_come_back_only_when_there_is_little_else() {
        let posts: Vec<Post> = (1..=12)
            .map(|i| post(i, &format!("a{i}"), 0, None))
            .collect();
        let ids = feed(&posts, &[], &["p1", "p2", "p3", "p4"], 1);
        assert!(
            ids.iter()
                .all(|id| !["p1", "p2", "p3", "p4"].contains(&id.as_str()))
        );
        assert_eq!(feed(&posts[..3], &[], &["p1", "p2", "p3"], 1).len(), 3);
        assert!(feed(&[], &[], &[], 1).is_empty());
    }
}
