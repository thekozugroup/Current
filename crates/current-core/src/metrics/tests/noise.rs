//! What changed, and whether it is more than answers that vary.

use super::*;

#[test]
fn minds_changed_is_read_against_the_noise() {
    let mut d = data(&[1.0, 1.0, 0.0, -1.0], &[1.0, 0.0, 0.0, 1.0]);
    let minds = run(&d).minds_changed.unwrap();
    assert_eq!((minds.changed.count, minds.changed.total), (2, 4));
    assert_eq!((minds.noise, minds.detectable), (None, None));
    let moved = |from, to| {
        let flow = minds.flows.iter().find(|f| f.from == from && f.to == to);
        flow.unwrap().count
    };
    assert_eq!(minds.flows.len(), 9);
    assert_eq!(moved(Band::Oppose, Band::Support), 1);
    assert_eq!(moved(Band::Support, Band::Neutral), 1);
    assert_eq!(moved(Band::Neutral, Band::Neutral), 1);

    for (i, stance) in [1.0, 1.0, 0.0, 0.0].into_iter().enumerate() {
        d.states.push(state(i, Stage::Stability, 0, stance));
    }
    let r = run(&d);
    // Two against one of four says nothing, although two is more.
    assert_eq!(r.minds_changed.as_ref().unwrap().detectable, Some(false));
    assert!(kinds(&r).contains(&WarningKind::WithinNoise));
    // The stability check never counts as a view.
    assert_eq!(r.opinion.len(), 3);
}

/// Forty people of whom `moved` go from opposing to supporting. Asked twice, `noisy` of them
/// gave the other answer.
fn moved_against_noise(moved: usize, noisy: usize) -> RunData {
    let last: Vec<f64> = (0..40)
        .map(|i| if i < moved { 1.0 } else { -1.0 })
        .collect();
    let mut d = data(&[-1.0; 40], &last);
    for i in 0..40 {
        // From the other end, so that noise and change are not the same people.
        let stance = if i >= 40 - noisy { 1.0 } else { -1.0 };
        d.states.push(state(i, Stage::Stability, 0, stance));
    }
    d
}

/// An effect is claimed only when the interval of the difference to the noise leaves out 0.
#[test]
fn an_effect_over_noise_needs_more_than_a_larger_number() {
    for (moved, noisy, detectable, note) in [
        (0, 0, false, "No views changed."),
        (
            5,
            4,
            false,
            "Asking the same question twice changed 4 of 40 views. The change after the discussion cannot be told apart from that.",
        ),
        (
            1,
            0,
            false,
            "Asking the same question twice changed none of 40 views. The change after the discussion cannot be told apart from that.",
        ),
        (
            20,
            4,
            true,
            "Asking the same question twice changed 4 of 40 views. The change after the discussion is larger than that.",
        ),
    ] {
        let r = run(&moved_against_noise(moved, noisy));
        let minds = r.minds_changed.as_ref().unwrap();
        assert_eq!(minds.detectable, Some(detectable), "{moved} {noisy}");
        assert_eq!(minds.note, note);
        let over = minds.over_noise.unwrap();
        assert_eq!(over.low > 0.0, detectable, "{over:?}");
        // Without any change there is no effect to doubt.
        let warned = kinds(&r).contains(&WarningKind::WithinNoise);
        assert_eq!(warned, !detectable && moved > 0);
        let expected = (moved > 0).then_some(detectable);
        assert_eq!(
            r.support.change_beyond_noise.filter(|_| moved > 0),
            expected
        );
        assert_eq!(
            headline(&r).support_change_beyond_noise,
            r.support.change_beyond_noise
        );
        assert_eq!(
            r.sentiment.change_beyond_noise,
            r.support.change_beyond_noise
        );
    }
    // People without a clear position could undo it.
    let mut d = moved_against_noise(20, 4);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        if s.agent_id == "a0" || s.agent_id.as_str() >= "a37" && s.agent_id.len() == 3 {
            s.stance = None;
        }
    }
    let r = run(&d);
    let minds = r.minds_changed.unwrap();
    assert!(minds.in_doubt && minds.over_noise.unwrap().low > 0.0);
    assert_eq!(minds.detectable, Some(false));
    assert_eq!(r.support.change_beyond_noise, Some(false));
    assert!(
        minds
            .note
            .starts_with("Too many people gave no clear position")
    );
}

/// People who end where their repeated answer already was have not moved.
#[test]
fn a_change_the_repeated_answers_show_too_is_noise() {
    let mut d = moved_against_noise(20, 0);
    for s in &mut d.states {
        let i: usize = s.agent_id[1..].parse().unwrap();
        if s.stage == Stage::Stability && i < 20 {
            s.stance = Some(1.0);
        }
    }
    let r = run(&d);
    assert_eq!(r.support.change, Some(0.5));
    assert_eq!(r.support.change_beyond_noise, Some(false));
}

/// The same caution for options, scales and segments: the second asking repeats those too.
#[test]
fn every_change_is_read_against_the_noise() {
    let of = |moved: usize, repeated: bool| {
        let mut d = moved_against_noise(moved, 0);
        if !repeated {
            d.states.retain(|s| s.stage != Stage::Stability);
        }
        let shape = with_outcomes();
        d.config.outcomes = shape.config.outcomes;
        d.config.population.segments = shape.config.population.segments;
        for agent in &mut d.agents {
            agent.segment_id = Some("x".into());
        }
        for s in &mut d.states {
            let yes = s.stance > Some(0.0);
            let (option, value) = if yes { ("Yes", 8.0) } else { ("No", 3.0) };
            s.answers = BTreeMap::from([
                ("buy".into(), Answer::Choice(option.into())),
                ("trust".into(), Answer::Scale(value)),
            ]);
        }
        let r = run(&d);
        let Decision::Choice { options, .. } = &r.decisions[0] else {
            panic!()
        };
        let Decision::Scale {
            change_beyond_noise,
            ..
        } = &r.decisions[1]
        else {
            panic!()
        };
        [
            options[0].change_beyond_noise,
            options[1].change_beyond_noise,
            *change_beyond_noise,
            r.segments[0].support_change_beyond_noise,
        ]
    };
    assert_eq!(of(20, true), [Some(true); 4]);
    assert_eq!(of(2, true), [Some(false); 4]);
    assert_eq!(of(20, false), [None; 4]);
}

#[test]
fn decreases_can_be_clear() {
    let one = |stances: &[f64]| run(&data(stances, stances));
    let mut many = vec![1.0; 9];
    many.push(-1.0);
    let mut few = vec![-1.0; 9];
    few.push(1.0);
    let s = || crate::model::test_simulation();
    let down = compare((&s(), &one(&many)), (&s(), &one(&few)));
    let sides = |found: &Comparison| (found.support.a.count, found.support.b.count);
    assert_eq!((sides(&down), down.support.delta), ((9, 1), Some(-0.8)));
    assert!(
        down.support.clear && down.support.high < Some(0.0),
        "{down:?}"
    );
    let up = compare((&s(), &one(&few)), (&s(), &one(&many)));
    assert_eq!((sides(&up), up.support.delta), ((1, 9), Some(0.8)));
    assert!(up.support.clear && up.support.low > Some(0.0), "{up:?}");
}
