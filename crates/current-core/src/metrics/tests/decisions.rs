//! The answers to choices and scales.

use super::*;

/// On a scale from 0 to 1 a tenth is a lot, so nothing is rounded to it.
#[test]
fn a_narrow_scale_keeps_two_decimals() {
    assert_eq!(
        [(0.0, 1.0), (-1.0, 1.0), (1.0, 5.0)].map(|(a, b)| decimals(a, b)),
        [2, 2, 1]
    );
    let of = |max: f64, first: [f64; 4], last: [f64; 4]| {
        let mut d = with_outcomes();
        d.config.outcomes[1].scale_min = Some(0.0);
        d.config.outcomes[1].scale_max = Some(max);
        for s in &mut d.states {
            let i: usize = s.agent_id[1..].parse().unwrap();
            let value = if s.stage == Stage::Final {
                last[i]
            } else {
                first[i]
            };
            s.answers.insert("trust".into(), Answer::Scale(value));
        }
        let r = run(&d);
        let Decision::Scale {
            decimals,
            mean,
            median,
            change,
            distribution,
            ..
        } = &r.decisions[1]
        else {
            panic!()
        };
        (*decimals, *mean, *median, *change, distribution.len())
    };
    let narrow = of(1.0, [0.42; 4], [0.41, 0.44, 0.45, 0.49]);
    assert_eq!(narrow, (2, Some(0.45), Some(0.45), Some(0.03), 10));
    // 4.96 and 5 are the same to a reader, so there is no change.
    let wide = of(10.0, [5.0; 4], [4.8, 5.0, 5.0, 5.0]);
    assert_eq!(wide, (1, Some(5.0), Some(5.0), Some(0.0), 11));
    // From 4.95 to 5.03 is 0.1. Both means read 5, so rounding them first would hide it.
    let small = of(10.0, [4.9, 4.9, 5.0, 5.0], [5.0, 5.0, 5.0, 5.1]);
    assert_eq!((small.1, small.3), (Some(5.0), Some(0.1)));
}

#[test]
fn decisions_count_answers_not_agents() {
    let r = run(&with_outcomes());
    let [
        Decision::Choice {
            options,
            top,
            segments,
            ..
        },
        Decision::Scale {
            mean,
            median,
            baseline_mean,
            change,
            distribution,
            segments: means,
            ..
        },
        Decision::Open {
            answered,
            groups,
            ungrouped,
            ..
        },
    ] = &r.decisions[..]
    else {
        panic!("{:?}", r.decisions)
    };
    assert_eq!(top.as_deref(), Some("Yes"));
    assert_eq!(
        (
            options[0].latest.unwrap().count,
            options[0].latest.unwrap().total
        ),
        (3, 4)
    );
    // One agent did not answer the first time, so the first total is three.
    assert_eq!(
        (options[1].baseline.count, options[1].baseline.total),
        (3, 3)
    );
    assert_eq!(options[0].change, Some(0.75));
    assert_eq!(segments[1].counts, [1, 1]);

    assert_eq!((*mean, *median), (Some(6.0), Some(7.0)));
    assert_eq!((*baseline_mean, *change), (Some(4.0), Some(2.0)));
    assert_eq!(distribution.len(), 11);
    assert_eq!((distribution[7].count, distribution[10].count), (2, 1));
    assert_eq!(means[0].mean, Some(8.5));

    assert_eq!((*answered, ungrouped.len()), (4, 1));
    assert_eq!(
        (groups[0].label.as_str(), groups[0].share.count),
        ("Cost", 2)
    );

    assert_eq!(r.segments[0].top_decision.as_ref().unwrap().share.count, 2);
    // A tie has no winner.
    assert_eq!(r.segments[1].top_decision, None);
    assert!(r.segments.iter().all(|s| s.counts_only));
    assert_eq!(headline(&r).top_decision.unwrap().option, "Yes");
}

/// A row of the list has to tell a tie from a run without a choice. The first question counts,
/// also when only a later one has a winner.
#[test]
fn a_tie_leaves_its_answers_in_the_list() {
    let mut d = with_outcomes();
    let clear = |d: &RunData| {
        let row = headline(&run(d));
        let option = row.top_decision.map(|top| top.option);
        (option, row.top_decision_responses.map(|r| r.clear))
    };
    assert_eq!(clear(&d), (Some("Yes".to_owned()), Some(4)));
    let mut second = d.config.outcomes[0].clone();
    second.id = "more".into();
    d.config.outcomes.insert(1, second);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        s.answers
            .insert("more".into(), Answer::Choice("Yes".into()));
        if s.agent_id == "a2" {
            s.answers.insert("buy".into(), Answer::Choice("No".into()));
        }
    }
    assert_eq!(clear(&d), (None, Some(4)));
    d.config.outcomes.retain(|o| o.kind != OutcomeKind::Choice);
    assert_eq!(clear(&d), (None, None));
}

#[test]
fn histograms_cover_fractions_and_wide_scales() {
    let bins = histogram(&[0.0, 0.05, 1.0], 0.0, 1.0);
    assert_eq!((bins.len(), bins[0].count, bins[9].count), (10, 2, 1));
    // Every column takes what starts it, also where a division is not exact.
    let tenths: Vec<f64> = (0..10).map(|i| f64::from(i) / 5.0).collect();
    let bins = histogram(&tenths, 0.0, 2.0);
    assert!(bins.iter().all(|bin| bin.count == 1), "{bins:?}");
    let bins = histogram(&[0.0, 55.0, 100.0], 0.0, 100.0);
    assert_eq!(bins.len(), 10);
    assert_eq!((bins[0].count, bins[5].count, bins[9].count), (1, 1, 1));
}
