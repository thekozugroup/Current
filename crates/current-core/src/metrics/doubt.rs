//! When too few people are behind a number for it to speak for the group.

use super::{
    stats::count,
    types::{Bands, Responses},
};
use crate::model::AgentState;

/// Whether an answer in a poll tells anything: a position, a mood, an emotion, a confidence
/// or an answer to an outcome that could be read. `open` says whether the person also
/// answered an open question. An opinion in free text alone is no number.
pub(crate) fn usable(state: &AgentState, open: bool) -> bool {
    open || state.stance.is_some()
        || state.sentiment.is_some()
        || state.emotion.is_some()
        || state.confidence.is_some()
        || !state.answers.is_empty()
}

/// Whether enough people answered the final poll for it to stand for the group.
pub(crate) fn enough(answered: usize, people: usize) -> bool {
    answered > 0 && answered * 2 >= people
}

/// Whether so many people are missing that a mean or a share cannot speak for the group.
pub(super) fn many(missing: u32, people: u32) -> bool {
    missing > 0 && missing * 10 >= people
}

/// Whether the people without a clear answer could change how a question reads: a tenth of
/// everyone, or as many as lie between the two counts that are compared.
fn doubtful(responses: &Responses, gap: Option<u32>) -> bool {
    let missing = responses.left_out();
    many(missing, responses.people()) || (missing > 0 && gap.is_some_and(|gap| missing >= gap))
}

/// The counts with the verdict on them. Everything that asks whether a question is in
/// doubt, the warnings included, reads it from here.
pub(super) fn judged(mut responses: Responses, gap: Option<u32>) -> Responses {
    responses.in_doubt = doubtful(&responses, gap);
    responses
}

/// The same for the position on the statement.
pub(super) fn support_judged(responses: Responses, bands: &Bands) -> Responses {
    let gap = bands.support.count.abs_diff(bands.oppose.count);
    judged(responses, Some(gap))
}

/// How far the first option is ahead of the second. `None` with fewer than two.
pub(super) fn lead(counts: &[usize]) -> Option<u32> {
    let mut counts = counts.to_vec();
    counts.sort_unstable();
    let first = counts.pop()?;
    Some(count(first - counts.pop()?))
}
