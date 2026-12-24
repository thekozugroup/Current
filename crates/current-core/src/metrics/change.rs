//! What changed since the first answers, and whether it is more than answers that vary.

use std::collections::HashMap;

use super::{
    index::{Index, View},
    stats::{count, direction, newcombe, share},
    types::{Difference, Flow, MindsChanged, Share},
};
use crate::{
    model::{AgentState, Band},
    util::round_to,
};

/// The change between two shares. `None` when one of them has no one behind it.
pub(super) fn change(now: &Share, before: &Share) -> Option<f64> {
    Some(round_to(now.known()? - before.known()?, 4))
}

/// Whether answers that only vary could explain a change, to say so beside it.
pub(crate) fn may_be_noise(change: Option<f64>, beyond_noise: Option<bool>) -> bool {
    change.is_some_and(|change| change != 0.0) && beyond_noise == Some(false)
}

/// Whether a change since the first answers is more than answers that vary. `value` reads
/// what changed from a state, from 0 to 1. Everyone is compared with themselves, once with
/// the first answer and once with the repeated one: a change that depends on which of the
/// two is taken is noise. `None` without a change or without repeated answers.
pub(super) fn beyond_noise(
    index: &Index<'_>,
    views: &[View<'_>],
    change: Option<f64>,
    in_doubt: bool,
    value: impl Fn(&AgentState) -> Option<f64>,
) -> Option<bool> {
    let change = change?;
    let since = |before: &HashMap<&str, &AgentState>| -> Vec<f64> {
        views
            .iter()
            .filter_map(|view| {
                let before = before.get(view.agent.id.as_str())?;
                Some(value(view.state)? - value(before)?)
            })
            .collect()
    };
    let again = since(&index.stability);
    if again.is_empty() {
        return None;
    }
    let way = direction(&since(&index.baseline));
    let same_way = way == direction(&again) && f64::from(way) * change > 0.0;
    Some(same_way && !in_doubt)
}

/// `None` when no one took a clear position both times.
pub(super) fn minds_changed(
    index: &Index<'_>,
    views: &[View<'_>],
    in_doubt: bool,
) -> Option<MindsChanged> {
    const BANDS: [Band; 3] = [Band::Support, Band::Neutral, Band::Oppose];
    let pairs: Vec<(Band, Band)> = views
        .iter()
        .filter_map(|view| {
            let before = index.baseline.get(view.agent.id.as_str())?;
            Some((Band::of(before.stance?), Band::of(view.state.stance?)))
        })
        .collect();
    if pairs.is_empty() {
        return None;
    }
    let changed = share(pairs.iter().filter(|(a, b)| a != b).count(), pairs.len());
    let retest: Vec<bool> = index
        .stability
        .iter()
        .filter_map(|(agent, again)| {
            let before = index.baseline.get(agent)?;
            Some(Band::of(before.stance?) != Band::of(again.stance?))
        })
        .collect();
    let noise =
        (!retest.is_empty()).then(|| share(retest.iter().filter(|c| **c).count(), retest.len()));
    let over_noise = noise.map(|noise| {
        let pair = |share: Share| (f64::from(share.count), f64::from(share.total));
        let exact = |share: Share| f64::from(share.count) / f64::from(share.total);
        let (low, high) = newcombe(pair(changed), pair(noise));
        Difference {
            delta: round_to(exact(changed) - exact(noise), 4),
            low: round_to(low, 4),
            high: round_to(high, 4),
        }
    });
    let larger = over_noise.map(|difference| difference.low > 0.0);
    let detectable = larger.map(|larger| larger && !in_doubt);
    let note = match (noise, larger) {
        _ if changed.count == 0 => "No views changed.".to_owned(),
        (Some(_), Some(true)) if in_doubt => {
            "Too many people gave no clear position to say whether the discussion changed views."
                .to_owned()
        }
        (Some(noise), Some(larger)) => {
            let changed = match noise.count {
                0 => "none".to_owned(),
                count => count.to_string(),
            };
            let verdict = if larger {
                "is larger than that"
            } else {
                "cannot be told apart from that"
            };
            format!(
                "Asking the same question twice changed {changed} of {} views. The change after the discussion {verdict}.",
                noise.total
            )
        }
        _ => "First answers were not all asked twice, so some of this change may be chance."
            .to_owned(),
    };
    Some(MindsChanged {
        changed,
        noise,
        over_noise,
        detectable,
        in_doubt,
        flows: BANDS
            .into_iter()
            .flat_map(|from| BANDS.map(|to| (from, to)))
            .map(|(from, to)| Flow {
                from,
                to,
                count: count(pairs.iter().filter(|pair| **pair == (from, to)).count()),
            })
            .collect(),
        note,
    })
}
