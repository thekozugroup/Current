//! The results of each segment.

use super::{
    change::{beyond_noise, change},
    decisions::{leader, tally},
    index::{Index, View, moment_of},
    mood::moods,
    position::{bands, supports},
    stats::{average, count, share},
    types::{FinalSource, SegmentResult, TopDecision},
};
use crate::model::{OutcomeKind, Stage};

/// Segments smaller than this show counts instead of percentages.
const SMALL_SEGMENT: u32 = 10;
pub(super) fn in_segment<'a>(views: &[View<'a>], id: &str) -> Vec<View<'a>> {
    views
        .iter()
        .filter(|view| view.agent.segment_id.as_deref() == Some(id))
        .copied()
        .collect()
}

/// `polled` are the views of the poll that gives the result, or none without one.
pub(super) fn segments(
    index: &Index<'_>,
    views: &[View<'_>],
    polled: &[View<'_>],
    first: &[View<'_>],
    source: FinalSource,
) -> Vec<SegmentResult> {
    let data = index.data;
    let discussed = source != FinalSource::Baseline;
    let at = moment_of(source);
    let choice = data
        .config
        .outcomes
        .iter()
        .find(|outcome| outcome.kind == OutcomeKind::Choice);
    data.config
        .population
        .segments
        .iter()
        .map(|segment| {
            let members = in_segment(views, &segment.id);
            let now = bands(members.iter().map(|view| view.state));
            let before = bands(in_segment(first, &segment.id).iter().map(|view| view.state));
            let id = Some(segment.id.as_str());
            let responses = index.position(at, id, &now);
            let first_responses = index.position((Stage::Baseline, 0), id, &before);
            let in_doubt = responses.in_doubt || first_responses.in_doubt;
            let support_change = change(&now.support, &before.support).filter(|_| discussed);
            let felt = moods(members.iter().map(|view| view.state));
            SegmentResult {
                id: segment.id.clone(),
                name: segment.name.clone(),
                size: count(members.len()),
                bands: now,
                support_change,
                support_change_beyond_noise: beyond_noise(
                    index,
                    &members,
                    support_change,
                    in_doubt,
                    supports,
                ),
                responses,
                sentiment_responses: index.mood(at, id, felt.as_ref()),
                sentiment: average(members.iter().filter_map(|v| v.state.sentiment), 4),
                top_decision: choice.and_then(|outcome| {
                    let counts = tally(&in_segment(polled, &segment.id), outcome);
                    let top = leader(&counts)?;
                    Some(TopDecision {
                        outcome_id: outcome.id.clone(),
                        option: outcome.options.get(top)?.clone(),
                        share: share(*counts.get(top)?, counts.iter().sum()),
                    })
                }),
                counts_only: count(members.len()) < SMALL_SEGMENT,
            }
        })
        .collect()
}
