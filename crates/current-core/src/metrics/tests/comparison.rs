//! Two runs side by side.

use super::*;

/// Results that should not be used say so, and no difference to them is called clear.
#[test]
fn an_unusable_result_is_marked_and_never_clear() {
    let setup = crate::model::test_simulation();
    let against = run(&data(&[-1.0; 40], &[-1.0; 40]));
    let mut d = data(&[1.0; 40], &[1.0; 40]);
    let good = run(&d);
    let compared = compare((&setup, &against), (&setup, &good));
    assert!(compared.support.clear);
    assert_eq!(compared.unusable, SidePair::default());
    let marked = |r: &Results| -> Vec<WarningKind> {
        let warnings = r.reliability.warnings.iter();
        warnings.filter(|w| w.unusable).map(|w| w.kind).collect()
    };
    assert_eq!(marked(&good), []);
    d.states.iter_mut().for_each(|s| s.copied_example = true);
    let copied = run(&d);
    assert_eq!(marked(&copied), [WarningKind::CopiedExample]);
    d.states.iter_mut().for_each(|s| s.copied_example = false);
    d.config.population.size = 60;
    let few = run(&d);
    assert_eq!(marked(&few), [WarningKind::LowCoverage]);
    let verdicts = [&good, &copied, &few].map(|results| headline(results).unusable);
    assert_eq!(verdicts, [Some(false), Some(true), Some(true)]);
    for bad in [&copied, &few] {
        for (a, b, start) in [
            (
                &against,
                bad,
                "Do not use this comparison: the second run’s result is not usable. The setups",
            ),
            (
                bad,
                &against,
                "Do not use this comparison: the first run’s result is not usable. The setups",
            ),
            (
                bad,
                bad,
                "Do not use this comparison: neither run’s result is usable. The setups",
            ),
        ] {
            let compared = compare((&setup, a), (&setup, b));
            assert!(!compared.support.clear && compared.chance_note.is_none());
            let sides = [a, b].map(|side| std::ptr::eq(side, bad));
            assert_eq!([compared.unusable.a, compared.unusable.b], sides);
            assert!(compared.note.starts_with(start), "{}", compared.note);
        }
    }
}

/// A comparison covers scales, and names every question that it leaves out.
#[test]
fn a_comparison_covers_scales_and_names_the_rest() {
    let setup = crate::model::test_simulation();
    let outcome = |id: &str, kind: OutcomeKind, max: f64| Outcome {
        id: id.into(),
        kind,
        prompt: format!("{id}?"),
        options: vec!["Yes".into(), "No".into()],
        scale_min: Some(0.0),
        scale_max: Some(max),
        ..Outcome::default()
    };
    let side = |outcomes: Vec<Outcome>, value: f64, status| {
        let mut d = data(&[0.0; 40], &[0.0; 40]);
        d.config.outcomes = outcomes;
        for s in &mut d.states {
            s.answers = BTreeMap::from([
                ("trust".into(), Answer::Scale(value)),
                ("buy".into(), Answer::Choice("Yes".into())),
            ]);
        }
        if status != DONE {
            d.states.retain(|s| s.stage != Stage::Final);
        }
        compute("s", status, &d).unwrap()
    };
    use OutcomeKind::{Choice, Open, Scale};
    let a = side(
        vec![
            outcome("trust", Scale, 10.0),
            outcome("buy", Choice, 0.0),
            outcome("why", Open, 0.0),
            outcome("kind", Choice, 0.0),
            outcome("ends", Scale, 10.0),
            outcome("first", Open, 0.0),
        ],
        4.0,
        DONE,
    );
    let theirs = vec![
        outcome("buy", Choice, 0.0),
        outcome("trust", Scale, 10.0),
        outcome("why", Open, 0.0),
        outcome("kind", Scale, 10.0),
        outcome("ends", Scale, 5.0),
        outcome("second", Choice, 0.0),
    ];
    let b = side(theirs.clone(), 7.0, DONE);
    let found = compare((&setup, &a), (&setup, &b));
    let [scale] = &found.scales[..] else {
        panic!("{:?}", found.scales)
    };
    assert_eq!(
        (scale.a, scale.b, scale.delta),
        (Some(4.0), Some(7.0), Some(3.0))
    );
    // Worked out by hand: 0.4 and 0.7 of the scale, 40 people each, no spread.
    assert_eq!(
        (scale.low, scale.high, scale.clear),
        (Some(2.19), Some(3.44), true)
    );
    assert_eq!((scale.decimals, scale.prompt.as_str()), (1, "trust?"));
    // Support, two options and one scale.
    assert_eq!(found.differences, 4);
    let chance = "A clear difference is beyond chance among the people in these two runs. Whole runs vary too, so run each setup again to check. Of the 4 differences here, about 1 in 20 can look clear by chance.";
    assert_eq!(found.chance_note.as_deref(), Some(chance));
    assert_eq!(
        found.note,
        format!(
            "The setups are the same, so any difference shows how much results vary between runs. {chance}"
        )
    );
    use NotComparedReason as Why;
    let named = |found: &Comparison| -> Vec<(String, Why, String)> {
        (found.not_compared.iter())
            .map(|left| (left.prompt.clone(), left.reason, left.message.clone()))
            .collect()
    };
    let left_out =
        |prompt: &str, reason, why: &str| (prompt.to_owned(), reason, format!("{why}: “{prompt}”"));
    let open = left_out("why?", Why::Open, "Answers in free text are not compared");
    assert_eq!(
        named(&found),
        [
            open.clone(),
            left_out(
                "kind?",
                Why::DifferentKind,
                "The two runs ask for different kinds of answers to this question"
            ),
            left_out(
                "ends?",
                Why::DifferentScale,
                "The two runs use different scales for this question"
            ),
            left_out(
                "first?",
                Why::OnlyInFirst,
                "Only the first run asks this question"
            ),
            left_out(
                "second?",
                Why::OnlyInSecond,
                "Only the second run asks this question"
            ),
        ]
    );
    // Without a final poll there is no answer to compare, and the questions do not vanish.
    let stopped = side(theirs.clone(), 7.0, SimulationStatus::Cancelled);
    let late = |prompt| {
        left_out(
            prompt,
            Why::NoFinalPoll,
            "A run without a final poll has no final answers to this question",
        )
    };
    const END: &str = "the last round of discussion";
    for (first, second, sources, which) in [
        (&b, &stopped, ["its final poll", END], "second"),
        (&stopped, &b, [END, "its final poll"], "first"),
    ] {
        let found = compare((&setup, first), (&setup, second));
        assert!(found.scales.is_empty() && found.decisions.is_empty());
        assert_eq!(
            named(&found),
            [
                late("buy?"),
                late("trust?"),
                open.clone(),
                late("kind?"),
                late("ends?"),
                late("second?"),
            ]
        );
        assert_eq!(
            found.note,
            format!(
                "The setups are the same, but these are not the final polls of two completed runs, so the difference does not show how much results vary between runs. The first run’s numbers come from {}, the second run’s from {}. The {which} run was not completed.",
                sources[0], sources[1]
            )
        );
    }
    // Options that only one side offers are left out, and that is said.
    let mut other = theirs;
    other[0].options.push("Later".into());
    let other = side(other, 7.0, DONE);
    let found = compare((&setup, &b), (&setup, &other));
    assert_eq!(
        named(&found),
        [
            left_out(
                "buy?",
                Why::DifferentOptions,
                "Only one run offers some options of this question"
            ),
            open,
        ]
    );
    let shared = found.decisions[0].options.iter();
    let shared: Vec<_> = shared
        .map(|o| (o.option.as_str(), o.change.delta))
        .collect();
    assert_eq!(shared, [("Yes", Some(0.0)), ("No", Some(0.0))]);
    assert_eq!(found.scales[0].delta, Some(0.0));
    assert!(!found.scales[0].clear);
}

/// Two runs with one seed have the same mix of people, so they show less of the variation.
#[test]
fn a_shared_seed_is_said() {
    let mut setup = crate::model::test_simulation();
    let r = run(&data(&[0.0; 4], &[1.0; 4]));
    let note = |a: &Simulation, b: &Simulation| compare((a, &r), (b, &r)).note;
    setup.config.seed = Some(7);
    assert_eq!(
        note(&setup, &setup),
        "The setups and seeds are the same, so any difference shows how much results vary with the same mix of people. With another seed they can vary more."
    );
    let mut other = setup.clone();
    other.config.seed = Some(8);
    assert_eq!(
        note(&setup, &other),
        "The setups are the same, so any difference shows how much results vary between runs."
    );
}

#[test]
fn compare_names_what_each_side_measured() {
    use FinalSource::{Baseline, LastRound, Poll};
    use SimulationStatus::{Cancelled, Completed, Failed};
    let setup = crate::model::test_simulation();
    let note = |a: (FinalSource, SimulationStatus), b: (FinalSource, SimulationStatus)| {
        let side = |(source, status)| {
            let mut r = run(&data(&[0.0; 4], &[1.0; 4]));
            (r.final_source, r.status) = (source, status);
            r
        };
        compare((&setup, &side(a)), (&setup, &side(b))).note
    };
    let runs = [
        (Poll, Completed),
        (Poll, Cancelled),
        (LastRound, Failed),
        (Baseline, Cancelled),
        (Baseline, Completed),
    ];
    let name = |source| match source {
        Poll => "its final poll",
        LastRound => "the last round of discussion",
        Baseline => "the first answers",
    };
    for a in runs {
        for b in runs {
            let mut expected = if (a, b) == ((Poll, Completed), (Poll, Completed)) {
                "The setups are the same, so any difference shows how much results vary between runs."
            } else {
                "The setups are the same, but these are not the final polls of two completed runs, so the difference does not show how much results vary between runs."
            }
            .to_owned();
            expected += &match (a.0, b.0) {
                (Poll, Poll) => String::new(),
                (one, two) if one == two => {
                    format!(" Both runs’ numbers come from {}.", name(one))
                }
                (one, two) => format!(
                    " The first run’s numbers come from {}, the second run’s from {}.",
                    name(one),
                    name(two)
                ),
            };
            expected += match (a.1 == Completed, b.1 == Completed) {
                (true, true) => "",
                (false, true) => " The first run was not completed.",
                (true, false) => " The second run was not completed.",
                (false, false) => " Neither run was completed.",
            };
            assert_eq!(note(a, b), expected);
        }
    }
    // A factor is no explanation when the sides were measured at different points.
    let mut other = setup.clone();
    other.config.factors = vec![crate::model::Factor {
        name: "Price".into(),
        value: "5".into(),
        ..Default::default()
    }];
    let polled = run(&data(&[0.0; 4], &[1.0; 4]));
    let first = run(&data(&[0.0; 4], &[]));
    assert_eq!(
        compare((&setup, &polled), (&other, &first)).note,
        "One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it. The first run’s numbers come from its final poll, the second run’s from the first answers. A clear difference is beyond chance among the people in these two runs. Whole runs vary too, so run each setup again to check."
    );
}

#[test]
fn a_comparison_with_a_side_in_doubt_claims_nothing() {
    let setup = crate::model::test_simulation();
    let mut other = setup.clone();
    other.config.factors = vec![crate::model::Factor {
        name: "Price".into(),
        value: "5".into(),
        ..Default::default()
    }];
    let side = |stance: f64, unclear: usize| {
        let mut d = data(&[stance; 30], &[stance; 30]);
        for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
            if s.agent_id[1..].parse::<usize>().unwrap() < unclear {
                s.stance = None;
            }
        }
        run(&d)
    };
    let whole = compare((&setup, &side(-1.0, 0)), (&other, &side(1.0, 2)));
    assert_eq!((whole.support.clear, whole.caveat), (true, None));
    assert_eq!(whole.support.delta, Some(1.0));
    const LARGER: &str = "One factor differs, and the difference in support is larger than chance among these people would explain.";
    const CHANCE: &str = "A clear difference is beyond chance among the people in these two runs. Whole runs vary too, so run each setup again to check.";
    assert_eq!(whole.note, format!("{LARGER} {CHANCE}"));
    for (a, b) in [(3, 0), (0, 3)] {
        let found = compare((&setup, &side(-1.0, a)), (&other, &side(1.0, b)));
        assert!(!found.support.clear);
        assert_eq!(found.caveat, Some(ComparisonCaveat::MissingAnswers));
        assert_eq!(
            found.note,
            "One factor differs, but the difference in support cannot be called clear. People without a clear answer could explain the difference in support."
        );
        let [mine, theirs] = [found.support_responses.a, found.support_responses.b];
        assert_eq!(
            (mine.unwrap().in_doubt, theirs.unwrap().in_doubt),
            (a > 0, b > 0)
        );
    }
    // A run that was stopped is named, whichever side it is on.
    let polled = side(-1.0, 0);
    let mut stopped = side(1.0, 0);
    stopped.status = SimulationStatus::Cancelled;
    let mut unpolled = side(1.0, 0);
    unpolled.final_source = FinalSource::LastRound;
    const APART: &str = "One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it.";
    const POLL: &str = "its final poll";
    const ROUND: &str = "the last round of discussion";
    let sources = |a: &str, b: &str| {
        format!("{APART} The first run’s numbers come from {a}, the second run’s from {b}.")
    };
    for (a, b, delta, expected) in [
        (
            &polled,
            &stopped,
            1.0,
            format!("{LARGER} The second run was not completed."),
        ),
        (
            &stopped,
            &polled,
            -1.0,
            format!("{LARGER} The first run was not completed."),
        ),
        (&polled, &unpolled, 1.0, sources(POLL, ROUND)),
        (&unpolled, &polled, -1.0, sources(ROUND, POLL)),
    ] {
        let found = compare((&setup, a), (&other, b));
        assert_eq!(found.caveat, Some(ComparisonCaveat::PartialRun));
        assert_eq!(found.support.delta, Some(delta));
        assert_eq!(found.note, format!("{expected} {CHANCE}"));
    }

    // Each decision has a verdict of its own.
    let sure = run(&split(30, 0, 0, 0));
    let unsure = run(&split(0, 26, 4, 0));
    let found = compare((&setup, &sure), (&other, &unsure));
    let changes = |found: &Comparison| -> Vec<(String, Option<f64>, bool)> {
        let [decision] = &found.decisions[..] else {
            panic!("{:?}", found.decisions)
        };
        assert_eq!(decision.prompt, "Buy?");
        (decision.options.iter())
            .map(|o| (o.option.clone(), o.change.delta, o.change.clear))
            .collect()
    };
    let expected = |clear| {
        [
            ("Yes".to_owned(), Some(-1.0), clear),
            ("No".to_owned(), Some(1.0), clear),
        ]
    };
    assert_eq!(
        found.decisions[0].caveat,
        Some(ComparisonCaveat::MissingAnswers)
    );
    assert_eq!(changes(&found), expected(false));
    let found = compare((&setup, &sure), (&other, &run(&split(0, 30, 0, 0))));
    assert_eq!(found.decisions[0].caveat, None);
    assert_eq!(changes(&found), expected(true));
}

/// Two runs of 40 with one factor changed: 20 of 20 clear positions against 20 of 40.
#[test]
fn a_comparison_names_every_difference_the_missing_people_could_explain() {
    let setup = crate::model::test_simulation();
    let mut other = setup.clone();
    other.config.factors = vec![crate::model::Factor {
        name: "Price".into(),
        value: "5".into(),
        ..Default::default()
    }];
    let side = |no: usize, unclear: usize| {
        let mut d = split(20, no, unclear, 0);
        for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
            let i: usize = s.agent_id[1..].parse().unwrap();
            s.stance = match i {
                0..20 => Some(1.0),
                _ if i < 20 + no => Some(-1.0),
                _ => None,
            };
        }
        run(&d)
    };
    let (unsure, sure) = (side(0, 20), side(20, 0));
    let doubt = " People without a clear answer could explain the difference in support and in the answers to “Buy?”";
    const UNCLEAR: &str =
        "One factor differs, but the difference in support cannot be called clear.";
    for (a, b, delta) in [(&unsure, &sure, -0.5), (&sure, &unsure, 0.5)] {
        let found = compare((&setup, a), (&other, b));
        assert_eq!(found.support.delta, Some(delta));
        assert_eq!(found.decisions[0].options[0].change.delta, Some(delta));
        let decision = &found.decisions[0];
        for (change, caveat) in [
            (&found.support, found.caveat),
            (&decision.options[0].change, decision.caveat),
        ] {
            // The interval alone would call it a difference.
            assert!(change.low.unwrap() > 0.0 || change.high.unwrap() < 0.0);
            assert!(!change.clear);
            assert_eq!(caveat, Some(ComparisonCaveat::MissingAnswers));
        }
        assert_eq!(found.note, format!("{UNCLEAR}{doubt}"));
    }

    // Whatever else the note has to say.
    let mut far = other.clone();
    far.config.question = "Something else?".into();
    let note =
        |a: (&crate::Simulation, &Results), b: (&crate::Simulation, &Results)| compare(a, b).note;
    assert_eq!(
        note((&setup, &unsure), (&setup, &sure)),
        format!(
            "The setups are the same, so any difference shows how much results vary between runs.{doubt}"
        )
    );
    assert_eq!(
        note((&setup, &unsure), (&far, &sure)),
        format!(
            "More than the factors differ, so the factors alone do not explain the difference.{doubt}"
        )
    );
    assert_eq!(
        note((&setup, &sure), (&other, &sure)),
        "One factor differs, and the difference in support is small enough to be chance."
    );

    // Only what is in doubt is named, and nothing where there is no difference to explain.
    let mut positions = split(20, 20, 0, 0);
    for s in positions
        .states
        .iter_mut()
        .filter(|s| s.stage == Stage::Final)
    {
        s.stance = None;
    }
    let nobody = run(&positions);
    assert_eq!(
        note((&setup, &nobody), (&other, &unsure)),
        "One factor differs, but no one took a clear position on one side, so support cannot be compared. People without a clear answer could explain the difference in the answers to “Buy?”"
    );
    let mut answers = split(20, 20, 0, 0);
    for s in answers
        .states
        .iter_mut()
        .filter(|s| s.stage == Stage::Final)
    {
        s.stance = Some(1.0);
    }
    let certain = run(&answers);
    let mut few = answers;
    for s in (few.states.iter_mut())
        .filter(|s| s.stage == Stage::Final)
        .take(4)
    {
        s.stance = None;
    }
    assert_eq!(
        note((&setup, &run(&few)), (&other, &certain)),
        format!("{UNCLEAR} People without a clear answer could explain the difference in support.")
    );
}
