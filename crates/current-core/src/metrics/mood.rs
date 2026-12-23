//! How people feel: their mood and their emotions.

use super::{
    change::beyond_noise,
    doubt::{judged, lead},
    index::{Index, View, moment_of},
    stats::{mean, share},
    types::{EmotionShare, FinalSource, Moods, Sentiment},
};
use crate::{
    model::{AgentState, Emotion, Stage},
    util::round_to,
};

/// Sentiment in words.
pub(super) fn sentiment_label(value: f64) -> &'static str {
    match value {
        v if v <= -0.6 => "Very negative",
        v if v <= -0.2 => "Negative",
        v if v < 0.2 => "Mixed",
        v if v < 0.6 => "Positive",
        _ => "Very positive",
    }
}

/// People by mood. `None` when no one said how they feel.
pub(super) fn moods<'a>(states: impl Iterator<Item = &'a AgentState>) -> Option<Moods> {
    let felt: Vec<f64> = states.filter_map(|state| state.sentiment).collect();
    let of = |labels: [&str; 2]| {
        let in_it = felt
            .iter()
            .filter(|v| labels.contains(&sentiment_label(**v)));
        share(in_it.count(), felt.len())
    };
    (!felt.is_empty()).then(|| Moods {
        positive: of(["Positive", "Very positive"]),
        neutral: of(["Mixed"; 2]),
        negative: of(["Negative", "Very negative"]),
    })
}

pub(super) fn sentiment(
    index: &Index<'_>,
    views: &[View<'_>],
    first: &[View<'_>],
    source: FinalSource,
) -> Sentiment {
    let of = |views: &[View<'_>]| moods(views.iter().map(|view| view.state));
    let (latest, baseline) = (of(views), of(first));
    let exact = |views: &[View<'_>]| mean(views.iter().filter_map(|v| v.state.sentiment));
    let (now, before) = (exact(views), exact(first));
    let change = match (now, before) {
        (Some(now), Some(before)) if source != FinalSource::Baseline => Some(now - before),
        _ => None,
    };
    let at = moment_of(source);
    let responses = index.mood(at, None, latest.as_ref());
    let baseline_responses = index.mood((Stage::Baseline, 0), None, baseline.as_ref());
    let known: Vec<Emotion> = views.iter().filter_map(|v| v.state.emotion).collect();
    let felt = Emotion::ALL.map(|emotion| known.iter().filter(|felt| **felt == emotion).count());
    let mean = now.map(|mean| round_to(mean, 4));
    Sentiment {
        mean,
        baseline_mean: before.map(|mean| round_to(mean, 4)),
        label: mean.map(|mean| sentiment_label(mean).to_owned()),
        positive: latest.map(|moods| moods.positive),
        neutral: latest.map(|moods| moods.neutral),
        negative: latest.map(|moods| moods.negative),
        baseline,
        change_beyond_noise: beyond_noise(
            index,
            views,
            change,
            responses.in_doubt || baseline_responses.in_doubt,
            |state| state.sentiment.map(|felt| f64::midpoint(felt, 1.0)),
        ),
        responses,
        baseline_responses,
        emotions: Emotion::ALL
            .into_iter()
            .zip(felt)
            .map(|(emotion, people)| EmotionShare {
                emotion,
                share: share(people, known.len()),
            })
            .collect(),
        emotion_responses: judged(
            index.moment(at, None, |state| state.emotion.is_some()),
            lead(&felt),
        ),
    }
}
