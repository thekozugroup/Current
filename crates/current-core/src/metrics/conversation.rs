//! What happened in the discussion: how much was said, and whose posts got responses.

use std::collections::{HashMap, HashSet};

use super::{
    change::change,
    doubt::many,
    index::{Index, View},
    position::bands,
    stats::{count, ratio},
    types::{Engagement, NotablePost, NotableReason, RoundActivity, Voice, VoiceGap, Voices},
};
use crate::{
    model::{Action, AgentState, Post, PostKind, ReactionKind, Stage},
    storage::RunData,
    util::round_to,
};

/// Most voices listed.
const TOP_VOICES: usize = 8;
/// Most notable posts listed.
const NOTABLE_POSTS: usize = 5;
/// Engagement one post received from people other than its author.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Received {
    pub replies: u32,
    pub agrees: u32,
    pub disagrees: u32,
}

impl Received {
    pub(super) fn score(&self) -> f64 {
        2.0 * f64::from(self.replies) + f64::from(self.agrees) + 0.5 * f64::from(self.disagrees)
    }
}

pub(crate) fn received(data: &RunData) -> HashMap<&str, Received> {
    let authors: HashMap<&str, &str> = data
        .posts
        .iter()
        .map(|post| (post.id.as_str(), post.agent_id.as_str()))
        .collect();
    let mut totals: HashMap<&str, Received> = HashMap::new();
    for post in &data.posts {
        if let Some(parent) = post.parent_id.as_deref()
            && authors
                .get(parent)
                .is_some_and(|author| *author != post.agent_id)
        {
            totals.entry(parent).or_default().replies += 1;
        }
    }
    for reaction in &data.reactions {
        if authors
            .get(reaction.post_id.as_str())
            .is_some_and(|author| *author != reaction.agent_id)
        {
            let total = totals.entry(reaction.post_id.as_str()).or_default();
            match reaction.kind {
                ReactionKind::Agree => total.agrees += 1,
                ReactionKind::Disagree => total.disagrees += 1,
            }
        }
    }
    totals
}

pub(super) fn voices(index: &Index<'_>, views: &[View<'_>], in_doubt: bool) -> Voices {
    let mut per_agent: HashMap<&str, Received> = HashMap::new();
    for (post, got) in received(index.data) {
        if let Some(post) = index.posts.get(post) {
            let total = per_agent.entry(post.agent_id.as_str()).or_default();
            total.replies += got.replies;
            total.agrees += got.agrees;
            total.disagrees += got.disagrees;
        }
    }
    let everyones: f64 = per_agent.values().map(Received::score).sum();
    let mut top: Vec<Voice> = views
        .iter()
        .filter_map(|view| {
            let got = per_agent.get(view.agent.id.as_str())?;
            Some(Voice {
                agent_id: view.agent.id.clone(),
                name: view.agent.name.clone(),
                occupation: view.agent.occupation.clone(),
                segment_id: view.agent.segment_id.clone(),
                score: got.score(),
                // Whoever is in here got a response, so this is above 0.
                share: round_to(got.score() / everyones, 4),
                replies: got.replies,
                agrees: got.agrees,
                disagrees: got.disagrees,
                stance: view.state.stance,
            })
        })
        .collect();
    top.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.agent_id.cmp(&b.agent_id))
    });
    top.truncate(TOP_VOICES);

    let posters: HashSet<&str> = index
        .data
        .posts
        .iter()
        .filter(|post| post.round > 0)
        .map(|post| post.agent_id.as_str())
        .collect();
    let spoke: Vec<&AgentState> = (views.iter())
        .filter(|view| posters.contains(view.agent.id.as_str()))
        .map(|view| view.state)
        .collect();
    let posters = bands(spoke.iter().copied()).support;
    let silent = count(spoke.len()) - posters.total;
    let in_doubt = in_doubt || many(silent, count(spoke.len()));
    let everyone = bands(views.iter().map(|view| view.state)).support;
    let gap = change(&posters, &everyone).map(|gap| VoiceGap {
        posters,
        everyone,
        gap,
        in_doubt,
    });
    Voices { top, gap }
}

/// The posts with the most replies, agreement and disagreement, then those with the highest
/// score. A post is listed once, so one that leads twice makes room for another that is
/// level with it, or for none.
pub(super) fn notable_posts(index: &Index<'_>) -> Vec<NotablePost> {
    let received = received(index.data);
    let mut left: Vec<(&Post, Received)> = (index.data.posts.iter())
        .filter_map(|post| Some((post, *received.get(post.id.as_str())?)))
        .collect();
    // Among equals the higher score goes first, then the earlier post.
    left.sort_by(|(a, x), (b, y)| {
        (y.score().total_cmp(&x.score()))
            .then(a.seq.cmp(&b.seq))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut found = Vec::new();
    for reason in [
        NotableReason::MostReplies,
        NotableReason::MostAgreement,
        NotableReason::MostDisagreement,
    ] {
        let of = |got: &Received| match reason {
            NotableReason::MostReplies => got.replies,
            NotableReason::MostAgreement => got.agrees,
            _ => got.disagrees,
        };
        let most = received.values().map(of).max().unwrap_or_default();
        let at = left.iter().position(|(_, got)| most > 0 && of(got) == most);
        found.extend(at.map(|at| (reason, left.remove(at))));
    }
    let others = left
        .into_iter()
        .map(|post| (NotableReason::NextByScore, post));
    found.extend(others);
    found.truncate(NOTABLE_POSTS);
    found
        .into_iter()
        .map(|(reason, (post, got))| {
            let author = index.agents.get(post.agent_id.as_str());
            NotablePost {
                post_id: post.id.clone(),
                reason,
                agent_id: post.agent_id.clone(),
                agent_name: index.name(&post.agent_id),
                occupation: author.map_or_else(String::new, |agent| agent.occupation.clone()),
                round: post.round,
                text: post.content.clone(),
                stance: index.quote(post).stance,
                replies: got.replies,
                agrees: got.agrees,
                disagrees: got.disagrees,
            }
        })
        .collect()
}

pub(super) fn engagement(data: &RunData) -> Engagement {
    let last = data
        .states
        .iter()
        .filter(|state| state.stage == Stage::Round)
        .map(|state| state.round)
        .max()
        .unwrap_or(0);
    let (mut all_active, mut all_participants) = (0, 0);
    let rounds = (1..=last)
        .map(|round| {
            let mut activity = RoundActivity {
                round,
                active: 0,
                participants: 0,
                participation: None,
                posts: 0,
                replies: 0,
                agrees: 0,
                disagrees: 0,
            };
            for state in data
                .states
                .iter()
                .filter(|state| state.stage == Stage::Round && state.round == round)
            {
                activity.active += u32::from(state.action != Action::Idle);
                activity.participants += u32::from(state.action.is_participation());
                match state.action {
                    Action::Post => activity.posts += 1,
                    Action::Reply => activity.replies += 1,
                    Action::Agree => activity.agrees += 1,
                    Action::Disagree => activity.disagrees += 1,
                    Action::Pass | Action::Idle | Action::Failed => {}
                }
            }
            all_active += activity.active;
            all_participants += activity.participants;
            activity.participation =
                (activity.active > 0).then(|| ratio(activity.participants, activity.active));
            activity
        })
        .collect();
    let kind = |kind| count(data.posts.iter().filter(|post| post.kind == kind).count());
    Engagement {
        posts: kind(PostKind::Post),
        replies: kind(PostKind::Reply),
        reactions: count(data.reactions.len()),
        participation: (all_active > 0).then(|| ratio(all_participants, all_active)),
        rounds,
    }
}
