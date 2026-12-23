//! Differences between two simulations.

use super::{
    stats::Z,
    types::{
        Comparison, Decision, DecisionDelta, FactorDifference, OptionDelta, Results, Share,
        ShareDelta,
    },
};
use crate::{
    model::Simulation,
    util::{one_line, round_to},
};

/// Compares two finished simulations: `b - a` for support and every shared choice.
pub fn compare(a: (&Simulation, &Results), b: (&Simulation, &Results)) -> Comparison {
    let factors = factor_differences(a.0, b.0);
    let other_differences = other_differences(a.0, b.0);
    let support = delta(a.1.support.latest.support, b.1.support.latest.support);
    let decisions =
        a.1.decisions
            .iter()
            .filter_map(|decision| {
                let Decision::Choice {
                    prompt, options, ..
                } = decision
                else {
                    return None;
                };
                let theirs = b.1.decisions.iter().find_map(|other| match other {
                    Decision::Choice {
                        prompt: other,
                        options,
                        ..
                    } if same(prompt, other) => Some(options),
                    _ => None,
                })?;
                let options: Vec<OptionDelta> = options
                    .iter()
                    .filter_map(|mine| {
                        let other = theirs.iter().find(|o| same(&o.option, &mine.option))?;
                        Some(OptionDelta {
                            option: mine.option.clone(),
                            change: delta(mine.latest, other.latest),
                        })
                    })
                    .collect();
                (!options.is_empty()).then(|| DecisionDelta {
                    prompt: prompt.clone(),
                    options,
                })
            })
            .collect();
    let note = if !other_differences.is_empty() {
        "The setups differ in more than their factors, so the difference cannot be put down to the factors alone."
    } else if factors.is_empty() {
        "The setups are the same, so any difference shows how much results vary between runs."
    } else if factors.len() > 1 {
        "Several factors differ. Change one at a time to see what each does."
    } else if support.clear {
        "One factor differs, and the difference in support is larger than chance alone would explain."
    } else {
        "One factor differs, and the difference in support is small enough to be chance."
    };
    Comparison {
        a: a.0.id.clone(),
        b: b.0.id.clone(),
        factors,
        other_differences,
        support,
        decisions,
        note: note.to_owned(),
    }
}

fn same(a: &str, b: &str) -> bool {
    one_line(a).to_lowercase() == one_line(b).to_lowercase()
}

fn delta(a: Share, b: Share) -> ShareDelta {
    let variance = |s: Share| {
        if s.total == 0 {
            0.0
        } else {
            s.share * (1.0 - s.share) / f64::from(s.total)
        }
    };
    let delta = b.share - a.share;
    let margin = Z * (variance(a) + variance(b)).sqrt();
    let (low, high) = ((delta - margin).max(-1.0), (delta + margin).min(1.0));
    ShareDelta {
        a,
        b,
        delta: round_to(delta, 4),
        low: round_to(low, 4),
        high: round_to(high, 4),
        clear: a.total > 0 && b.total > 0 && (low > 0.0 || high < 0.0),
    }
}

fn factor_differences(a: &Simulation, b: &Simulation) -> Vec<FactorDifference> {
    let (mine, theirs) = (&a.config.factors, &b.config.factors);
    let mut differences: Vec<FactorDifference> = mine
        .iter()
        .filter_map(|factor| {
            let other = theirs
                .iter()
                .find(|other| same(&other.name, &factor.name))
                .map(|other| other.value.clone());
            let equal = other
                .as_ref()
                .is_some_and(|other| same(other, &factor.value));
            (!equal).then(|| FactorDifference {
                name: factor.name.clone(),
                a: Some(factor.value.clone()),
                b: other,
            })
        })
        .collect();
    differences.extend(
        theirs
            .iter()
            .filter(|factor| !mine.iter().any(|other| same(&other.name, &factor.name)))
            .map(|factor| FactorDifference {
                name: factor.name.clone(),
                a: None,
                b: Some(factor.value.clone()),
            }),
    );
    differences
}

fn other_differences(a: &Simulation, b: &Simulation) -> Vec<String> {
    let (x, y) = (&a.config, &b.config);
    let segments = |s: &Simulation| -> Vec<(String, String, i64)> {
        s.config
            .population
            .segments
            .iter()
            .map(|s| {
                let share = (s.share * 100.0).round() as i64;
                (one_line(&s.name), one_line(&s.description), share)
            })
            .collect()
    };
    let events = |s: &Simulation| -> Vec<(u32, String)> {
        s.config
            .events
            .iter()
            .map(|e| (e.round, one_line(&e.content)))
            .collect()
    };
    [
        ("Question", same(&x.question, &y.question)),
        ("Background", same(&x.context, &y.context)),
        ("Population size", x.population.size == y.population.size),
        ("Segments", segments(a) == segments(b)),
        ("Events", events(a) == events(b)),
        ("Rounds", x.rounds == y.rounds),
        ("Active share", x.active_share == y.active_share),
        ("Temperature", x.temperature == y.temperature),
        ("Model", a.model == b.model),
        ("Proposition", same(&a.proposition, &b.proposition)),
    ]
    .into_iter()
    .filter(|(_, equal)| !equal)
    .map(|(name, _)| name.to_owned())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::stats::share;

    #[test]
    fn interval_uses_both_samples() {
        let change = delta(share(12, 24), share(18, 24));
        assert_eq!(change.delta, 0.25);
        let margin = 1.96 * (0.25f64 / 24.0 + 0.1875 / 24.0).sqrt();
        assert!((change.high - (0.25 + margin)).abs() < 1e-4);
        assert!(!change.clear);
        assert!(delta(share(10, 100), share(60, 100)).clear);
        assert!(!delta(share(0, 0), share(5, 5)).clear);
    }
}
