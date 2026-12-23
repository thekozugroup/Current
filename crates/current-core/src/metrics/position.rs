//! Where people stand on the statement, how it moved, and how far they agree.

use super::{
    index::{Index, View},
    mood::moods,
    stats::{average, mean, share, stdev},
    types::{Bands, FinalSource, OpinionPoint, Score},
};
use crate::{
    model::{AgentState, Band, Stage},
    util::round_to,
};

/// 1 for someone who supports the statement, 0 for anyone else with a clear position.
pub(super) fn supports(state: &AgentState) -> Option<f64> {
    let support = Band::of(state.stance?) == Band::Support;
    Some(f64::from(u8::from(support)))
}

pub(super) fn bands<'a>(states: impl Iterator<Item = &'a AgentState>) -> Bands {
    let stances: Vec<f64> = states.filter_map(|state| state.stance).collect();
    let of = |band| {
        share(
            stances.iter().filter(|s| Band::of(**s) == band).count(),
            stances.len(),
        )
    };
    Bands {
        support: of(Band::Support),
        neutral: of(Band::Neutral),
        oppose: of(Band::Oppose),
        mean_stance: average(stances.iter().copied(), 4),
    }
}

pub(super) fn opinion(index: &Index<'_>) -> Vec<OpinionPoint> {
    let (source, last) = index.final_views();
    let point = |stage, round, label: String, states: &[&AgentState]| {
        let bands = bands(states.iter().copied());
        // Without a poll the last round is the result, with everything known by then.
        let ends = source == FinalSource::LastRound && round == index.last_round;
        let at = (stage, if ends { u32::MAX } else { round });
        let responses = index.position(at, None, &bands);
        let felt = moods(states.iter().copied());
        OpinionPoint {
            stage,
            round,
            label,
            bands,
            mean_sentiment: average(states.iter().filter_map(|s| s.sentiment), 4),
            consensus: consensus(states, responses.in_doubt),
            responses,
            sentiment_responses: index.mood(at, None, felt.as_ref()),
            events: if stage == Stage::Round {
                index
                    .data
                    .config
                    .events
                    .iter()
                    .filter(|event| event.round == round)
                    .map(|event| event.content.clone())
                    .collect()
            } else {
                Vec::new()
            },
        }
    };
    let mut points = vec![point(
        Stage::Baseline,
        0,
        "Start".to_owned(),
        &index.round_views(0),
    )];
    for round in 1..=index.last_round {
        let views = index.round_views(round);
        points.push(point(Stage::Round, round, format!("Round {round}"), &views));
    }
    if source == FinalSource::Poll {
        let states: Vec<&AgentState> = last.iter().map(|view| view.state).collect();
        points.push(point(
            Stage::Final,
            index.last_round,
            "Final poll".to_owned(),
            &states,
        ));
    }
    points
}

/// A score without anyone behind it.
fn no_score(in_doubt: bool) -> Score {
    Score {
        score: None,
        label: "No clear answers".to_owned(),
        note: None,
        in_doubt,
    }
}

/// `in_doubt` says that people without a clear position could change the picture. Then the
/// agreement of the others says nothing about how the model writes.
pub(super) fn consensus(states: &[&AgentState], in_doubt: bool) -> Score {
    let stances: Vec<f64> = states.iter().filter_map(|state| state.stance).collect();
    let Some(spread) = stdev(stances.iter().copied()) else {
        return no_score(in_doubt);
    };
    let score = (1.0 - spread).clamp(0.0, 1.0);
    let label = match score {
        s if s >= 0.8 => "Strong agreement",
        s if s >= 0.6 => "Broad agreement",
        s if s >= 0.4 => "Mixed views",
        _ => "Divided",
    };
    Score {
        score: Some(round_to(score, 4)),
        label: label.to_owned(),
        note: if stances.len() < 2 {
            Some("One person always agrees with themselves.".to_owned())
        } else {
            (score >= 0.8 && !in_doubt).then(|| {
                "Agreement this high can come from one model writing every answer.".to_owned()
            })
        },
        in_doubt,
    }
}

/// `2 x supporters x opponents x distance between their mean stances`.
pub(super) fn polarization(bands: &Bands, views: &[View<'_>], in_doubt: bool) -> Score {
    if bands.support.total == 0 {
        return no_score(in_doubt);
    }
    let camp = |band| {
        mean(
            views
                .iter()
                .filter_map(|v| v.state.stance)
                .filter(|stance| Band::of(*stance) == band),
        )
    };
    let (support, oppose) = (bands.support.share, bands.oppose.share);
    let score = match (camp(Band::Support), camp(Band::Oppose)) {
        (Some(for_it), Some(against)) => {
            (2.0 * support * oppose * (for_it - against)).clamp(0.0, 1.0)
        }
        // One camp alone is no split.
        _ => 0.0,
    };
    let label = match score {
        s if s < 0.1 => "Low",
        s if s < 0.3 => "Some",
        s if s < 0.6 => "High",
        _ => "Two camps",
    };
    Score {
        score: Some(round_to(score, 4)),
        label: label.to_owned(),
        note: None,
        in_doubt,
    }
}
