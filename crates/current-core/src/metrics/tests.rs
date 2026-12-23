use std::collections::BTreeMap;

use super::{decisions::histogram, stats::share, *};
use crate::model::{
    Action, Agent, Answer, Band, Emotion, Event, Follow, Issue, OpenAnswer, Outcome, OutcomeKind,
    Phase, Population, Post, PostKind, Reaction, ReactionKind, Segment, Simulation,
    SimulationConfig, Theme, Usage,
};

const DONE: SimulationStatus = SimulationStatus::Completed;

fn agent(id: usize, segment: Option<&str>) -> Agent {
    Agent {
        id: format!("a{id}"),
        name: format!("Agent {id}"),
        age: 40,
        occupation: "Baker".into(),
        location: "Town".into(),
        traits: Vec::new(),
        bio: String::new(),
        influence: 0.5,
        activity: 0.5,
        segment_id: segment.map(str::to_owned),
    }
}

fn state(id: usize, stage: Stage, round: u32, stance: f64) -> AgentState {
    AgentState {
        agent_id: format!("a{id}"),
        stage,
        round,
        stance: Some(stance),
        sentiment: Some(stance),
        emotion: Some(Emotion::Neutral),
        confidence: Some(0.6),
        action: Action::Pass,
        answers: BTreeMap::new(),
        reason: String::new(),
        kept_stance: false,
        unclear: Vec::new(),
        copied_example: false,
    }
}

fn post(id: &str, author: usize, round: u32, parent: Option<&str>, theme: Option<&str>) -> Post {
    Post {
        id: id.into(),
        seq: 1,
        round,
        agent_id: format!("a{author}"),
        kind: if parent.is_some() {
            PostKind::Reply
        } else {
            PostKind::Post
        },
        parent_id: parent.map(str::to_owned),
        content: format!("What {id} says about it, word {id}."),
        theme_id: theme.map(str::to_owned),
    }
}

/// Agents with a baseline and, when given, final stances.
fn data(baseline: &[f64], last: &[f64]) -> RunData {
    let mut states = Vec::new();
    for (i, stance) in baseline.iter().enumerate() {
        states.push(state(i, Stage::Baseline, 0, *stance));
    }
    for (i, stance) in last.iter().enumerate() {
        states.push(state(i, Stage::Round, 1, *stance));
    }
    for (i, stance) in last.iter().enumerate() {
        states.push(state(i, Stage::Final, 1, *stance));
    }
    RunData {
        config: SimulationConfig {
            rounds: u32::from(!last.is_empty()),
            population: Population {
                size: baseline.len() as u32,
                segments: Vec::new(),
            },
            ..SimulationConfig::default()
        },
        usage: Usage::default(),
        agents: (0..baseline.len()).map(|i| agent(i, None)).collect(),
        follows: Vec::<Follow>::new(),
        states,
        posts: Vec::new(),
        reactions: Vec::new(),
        themes: Vec::new(),
        open_answers: Vec::new(),
        issues: Vec::<Issue>::new(),
        report: None,
        ..RunData::default()
    }
}

fn run(data: &RunData) -> Results {
    compute("s", DONE, data).unwrap()
}

fn kinds(results: &Results) -> Vec<WarningKind> {
    results
        .reliability
        .warnings
        .iter()
        .map(|w| w.kind)
        .collect()
}

#[test]
fn nothing_before_the_first_answers() {
    let mut empty = data(&[], &[]);
    assert!(compute("s", SimulationStatus::Running, &empty).is_none());
    empty.agents.push(agent(0, None));
    assert!(compute("s", SimulationStatus::Running, &empty).is_none());
}

#[test]
fn support_bands_and_change() {
    // The edges of the neutral band belong to it.
    let r = run(&data(&[0.2, -0.2, -0.67, 0.0], &[0.33, -0.2, -0.67, 1.0]));
    let latest = r.support.latest;
    assert_eq!(
        (
            latest.support.count,
            latest.neutral.count,
            latest.oppose.count
        ),
        (2, 1, 1)
    );
    assert_eq!(r.support.change, Some(0.5));
    assert_eq!(latest.mean_stance, Some(0.115));
    assert_eq!(r.final_source, FinalSource::Poll);
    let labels: Vec<_> = r.opinion.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["Start", "Round 1", "Final poll"]);
}

#[test]
fn polarization_measures_two_camps() {
    let score = |stances: &[f64]| run(&data(stances, stances)).polarization.score;
    assert_eq!(score(&[1.0, 1.0, -1.0, -1.0]), Some(1.0));
    assert_eq!(score(&[0.5, 0.5, -0.5, -0.5]), Some(0.5));
    assert_eq!(score(&[1.0, 1.0, 1.0, 1.0]), Some(0.0));
    assert_eq!(score(&[0.0; 4]), Some(0.0));
    // One loud opponent among nine supporters is not two camps.
    let mut lone = vec![1.0; 9];
    lone.push(-1.0);
    assert_eq!(score(&lone), Some(0.36));
}

#[test]
fn consensus_is_one_minus_the_spread() {
    let score = |stances: &[f64]| run(&data(stances, stances)).consensus.score;
    assert_eq!(score(&[1.0, -1.0]), Some(0.0));
    assert_eq!(score(&[0.3, 0.3, 0.3]), Some(1.0));
    assert_eq!(score(&[0.5, -0.5]), Some(0.5));
}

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

/// A run stopped inside round 1 has some answers of the round and the first ones of
/// everybody else. None of those is a final answer to an outcome.
#[test]
fn a_run_stopped_in_the_first_round_has_no_final_answers() {
    let first_answers_only = |d: &RunData, source| {
        let r = compute("s", SimulationStatus::Cancelled, d).unwrap();
        assert_eq!(r.final_source, source);
        let Decision::Choice {
            options,
            top,
            segments,
            responses,
            ..
        } = &r.decisions[0]
        else {
            panic!()
        };
        assert!(
            options
                .iter()
                .all(|o| o.latest.is_none() && o.change.is_none())
        );
        assert_eq!(
            (options[1].baseline.count, top, responses),
            (3, &None, &None)
        );
        assert!(segments.iter().all(|s| s.total == 0 && s.counts == [0, 0]));
        let Decision::Scale {
            mean,
            exact_mean,
            spread,
            median,
            baseline_mean,
            change,
            answered,
            distribution,
            segments,
            responses,
            ..
        } = &r.decisions[1]
        else {
            panic!()
        };
        assert_eq!([*mean, *exact_mean, *spread, *median, *change], [None; 5]);
        assert_eq!(
            (*baseline_mean, *answered, responses),
            (Some(4.0), 0, &None)
        );
        assert!(distribution.iter().all(|bin| bin.count == 0));
        assert!(segments.iter().all(|s| s.total == 0 && s.mean.is_none()));
        assert!(r.segments.iter().all(|s| s.top_decision.is_none()));
        assert_eq!(headline(&r).top_decision, None);
        let r = r.reliability;
        assert_eq!((r.mean_confidence, r.confidence_responses), (None, None));
    };
    let mut d = with_outcomes();
    d.open_answers.clear();
    d.states
        .retain(|s| s.stage == Stage::Baseline || (s.stage == Stage::Round && s.agent_id == "a0"));
    first_answers_only(&d, FinalSource::LastRound);
    // The same when it stops before anyone in the round answers.
    d.states.retain(|s| s.stage == Stage::Baseline);
    first_answers_only(&d, FinalSource::Baseline);
    // While it runs, the first answers are what there is so far.
    let r = compute("s", SimulationStatus::Running, &d).unwrap();
    assert!(headline(&r).top_decision.is_some());
}

/// 14 of 24 people were asked before the final poll was stopped.
#[test]
fn people_a_stopped_poll_did_not_reach_are_counted() {
    let mut d = data(&[1.0; 24], &[1.0; 24]);
    d.states
        .retain(|s| s.stage != Stage::Final || s.agent_id[1..].parse::<usize>().unwrap() < 14);
    let r = compute("s", SimulationStatus::Cancelled, &d).unwrap();
    assert_eq!(r.final_source, FinalSource::Poll);
    let behind = r.support.responses;
    assert_eq!(
        (behind.asked, behind.clear, behind.not_reached),
        (14, 14, 10)
    );
    assert_eq!((behind.left_out(), behind.people()), (10, 24));
    assert!(behind.in_doubt && r.consensus.in_doubt);
    assert_eq!(
        missing(&r)[0].1,
        "The run ended before 10 of 24 people gave an answer on whether they support the statement. They are left out of the shares, so the real split may differ."
    );
    assert!(kinds(&r).contains(&WarningKind::LowCoverage));
    // One of them answered, but not clearly.
    d.states
        .iter_mut()
        .rfind(|s| s.stage == Stage::Final)
        .unwrap()
        .stance = None;
    let r = compute("s", SimulationStatus::Cancelled, &d).unwrap();
    assert!(
        missing(&r)[0].1.starts_with(
            "1 of 14 people gave no clear answer on whether they support the statement. The run ended before it asked 10 more."
        ),
        "{:?}",
        missing(&r)
    );
    // In a run that is still going they are only not asked yet.
    let r = compute("s", SimulationStatus::Running, &d).unwrap();
    assert_eq!(r.support.responses.not_reached, 0);
}

/// Mood, emotion and confidence say who is behind them, like support does.
#[test]
fn numbers_from_doubted_answers_are_marked() {
    let r = run(&data(&[0.5; 24], &[0.5; 24]));
    let full = Responses {
        asked: 24,
        clear: 24,
        ..Responses::default()
    };
    assert_eq!(r.sentiment.responses, full);
    assert_eq!(r.sentiment.emotion_responses, full);
    assert_eq!(r.reliability.confidence_responses, Some(full));
    assert!(!r.consensus.in_doubt && !r.polarization.in_doubt);
    assert!(!kinds(&r).contains(&WarningKind::MissingMood));

    let mut d = data(&[0.5; 24], &[0.5; 24]);
    d.config.population.segments = with_outcomes().config.population.segments;
    d.themes = vec![Theme {
        id: "t".into(),
        title: "T".into(),
        summary: String::new(),
    }];
    for (i, agent) in d.agents.iter_mut().enumerate() {
        agent.segment_id = Some(if i < 12 { "x" } else { "y" }.into());
    }
    d.posts = (0..24)
        .map(|i| post(&format!("p{i}"), i, 1, None, Some("t")))
        .collect();
    for s in &mut d.states {
        let i: usize = s.agent_id[1..].parse().unwrap();
        if s.stage != Stage::Baseline && i < 5 {
            (s.stance, s.sentiment) = (None, None);
            s.confidence = s.confidence.filter(|_| i > 2);
        }
    }
    let r = run(&d);
    assert_eq!(
        (r.sentiment.responses.clear, r.sentiment.responses.unclear),
        (19, 5)
    );
    assert!(r.sentiment.responses.in_doubt && !r.sentiment.baseline_responses.in_doubt);
    assert!(!r.sentiment.emotion_responses.in_doubt);
    assert_eq!(
        headline(&r).sentiment_responses,
        Some(r.sentiment.responses)
    );
    assert!(r.consensus.in_doubt && r.polarization.in_doubt);
    assert!(r.minds_changed.as_ref().unwrap().in_doubt);
    assert!(r.voices.gap.as_ref().unwrap().in_doubt);
    assert!(r.themes.items[0].lean_in_doubt && r.themes.items[0].sentiment_in_doubt);
    // Only the first segment has people without an answer.
    let doubts: Vec<_> = (r.segments.iter())
        .map(|s| {
            (
                s.responses.in_doubt,
                s.sentiment_responses.in_doubt,
                s.responses.asked,
            )
        })
        .collect();
    assert_eq!(doubts, [(true, true, 12), (false, false, 12)]);
    let doubts: Vec<_> = (r.opinion.iter())
        .map(|p| {
            (
                p.responses.in_doubt,
                p.sentiment_responses.in_doubt,
                p.consensus.in_doubt,
            )
        })
        .collect();
    assert_eq!(
        doubts,
        [
            (false, false, false),
            (true, true, true),
            (true, true, true)
        ]
    );
    let warning = r.reliability.warnings.iter();
    let warning = warning.clone().find(|w| w.kind == WarningKind::MissingMood);
    assert_eq!(
        warning.unwrap().message,
        "Up to 5 of 24 people gave no clear answer on their mood or confidence. They are left out of those numbers."
    );
}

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

fn with_outcomes() -> RunData {
    let mut d = data(&[0.0; 4], &[1.0, 1.0, 1.0, -1.0]);
    d.config.outcomes = vec![
        Outcome {
            id: "buy".into(),
            prompt: "Buy?".into(),
            options: vec!["Yes".into(), "No".into()],
            ..Outcome::default()
        },
        Outcome {
            id: "trust".into(),
            kind: OutcomeKind::Scale,
            ..Outcome::default()
        },
        Outcome {
            id: "why".into(),
            kind: OutcomeKind::Open,
            ..Outcome::default()
        },
    ];
    d.config.population.segments = ["x", "y"]
        .map(|id| Segment {
            id: id.into(),
            name: id.to_uppercase(),
            share: 50.0,
            ..Segment::default()
        })
        .to_vec();
    for (i, agent) in d.agents.iter_mut().enumerate() {
        agent.segment_id = Some(if i < 2 { "x" } else { "y" }.into());
    }
    let finals = [("Yes", 10.0), ("Yes", 7.0), ("Yes", 7.0), ("No", 0.0)];
    for s in &mut d.states {
        let i: usize = s.agent_id[1..].parse().unwrap();
        let (option, value) = match s.stage {
            Stage::Final => finals[i],
            Stage::Baseline if i < 3 => ("No", 4.0),
            _ => continue,
        };
        s.answers = BTreeMap::from([
            ("buy".into(), Answer::Choice(option.into())),
            ("trust".into(), Answer::Scale(value)),
        ]);
    }
    let answer = |agent: usize, text: &str, group: Option<&str>| OpenAnswer {
        outcome_id: "why".into(),
        agent_id: format!("a{agent}"),
        text: text.into(),
        group: group.map(str::to_owned),
    };
    d.open_answers = vec![
        answer(0, "Taste", Some("Quality")),
        answer(1, "Price", Some("Cost")),
        answer(2, "Too dear", Some("Cost")),
        answer(3, "Dunno", None),
    ];
    d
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

#[test]
fn themes_count_people_not_posts() {
    let mut d = data(&[0.0; 4], &[1.0, -1.0, 0.0, 0.0]);
    d.themes = ["t1", "t2", "t3"]
        .map(|id| Theme {
            id: id.into(),
            title: id.into(),
            summary: String::new(),
        })
        .to_vec();
    d.posts = vec![
        post("p1", 0, 0, None, Some("t1")),
        post("p2", 0, 1, None, Some("t1")),
        post("p3", 0, 1, None, Some("t1")),
        post("p4", 1, 0, None, Some("t2")),
        post("p5", 2, 0, None, Some("t2")),
        post("p6", 3, 0, None, None),
    ];
    let themes = run(&d).themes;
    // The empty theme is left out and two people beat one person with three posts.
    let order: Vec<_> = themes.items.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(order, ["t2", "t1"]);
    assert_eq!(
        (themes.items[0].authors.count, themes.items[0].authors.total),
        (2, 4)
    );
    assert_eq!(
        (themes.items[0].lean, themes.items[1].lean),
        (Some(-0.5), Some(1.0))
    );
    assert_eq!(
        (themes.items[1].posts, themes.items[1].quotes.len()),
        (3, 1)
    );
    assert_eq!(themes.other_posts, Some(1));
}

#[test]
fn voices_ignore_engagement_with_oneself() {
    let mut d = data(&[1.0, -1.0, -1.0], &[1.0, -1.0, -1.0]);
    d.posts = vec![
        post("p1", 0, 0, None, None),
        post("p2", 1, 1, Some("p1"), None),
        post("p3", 0, 1, Some("p1"), None),
        post("p4", 1, 0, None, None),
    ];
    let react = |agent: usize, post: &str, kind| Reaction {
        agent_id: format!("a{agent}"),
        post_id: post.into(),
        round: 1,
        kind,
    };
    d.reactions = vec![
        react(2, "p1", ReactionKind::Disagree),
        react(2, "p4", ReactionKind::Agree),
        react(1, "p4", ReactionKind::Agree),
    ];
    let voices = run(&d).voices;
    assert_eq!(voices.top.len(), 2);
    assert_eq!(
        (voices.top[0].agent_id.as_str(), voices.top[0].score),
        ("a0", 2.5)
    );
    assert_eq!((voices.top[1].agrees, voices.top[1].score), (1, 1.0));
    // Agents 0 and 1 wrote during the rounds; one of them supports, a third overall does.
    let gap = voices.gap.unwrap();
    assert_eq!((gap.posters.count, gap.posters.total), (1, 2));
    assert_eq!(gap.gap, 0.1667);
}

#[test]
fn participation_leaves_out_people_who_were_offline() {
    let mut d = data(&[0.0; 4], &[0.0; 4]);
    let actions = [Action::Post, Action::Pass, Action::Idle, Action::Failed];
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Round) {
        let i: usize = s.agent_id[1..].parse().unwrap();
        s.action = actions[i];
    }
    let engagement = run(&d).engagement;
    let round = &engagement.rounds[0];
    assert_eq!((round.active, round.participants, round.posts), (3, 1, 1));
    assert_eq!(engagement.participation, Some(0.3333));
}

#[test]
fn one_agent() {
    let r = run(&data(&[-1.0], &[1.0]));
    assert_eq!(
        (r.support.latest.support.share, r.support.change),
        (1.0, Some(1.0))
    );
    assert_eq!(
        (r.consensus.score, r.polarization.score),
        (Some(1.0), Some(0.0))
    );
    assert!(r.consensus.note.is_some());
    assert!(!kinds(&r).contains(&WarningKind::LowSpread));
}

#[test]
fn everyone_neutral_and_silent() {
    let r = run(&data(&[0.0; 5], &[0.0; 5]));
    assert_eq!(r.support.latest.neutral.share, 1.0);
    assert_eq!(
        (
            r.sentiment.label.as_deref().unwrap_or("none"),
            r.support.change
        ),
        ("Mixed", Some(0.0))
    );
    assert!(r.themes.items.is_empty() && r.voices.top.is_empty() && r.voices.gap.is_none());
    assert_eq!(
        (r.engagement.posts, r.engagement.participation),
        (0, Some(0.0))
    );
    assert_eq!(
        kinds(&r),
        [WarningKind::LowSpread, WarningKind::MissingAnalysis]
    );
}

#[test]
fn no_rounds_means_no_change_to_report() {
    let r = run(&data(&[1.0, 0.0, -1.0], &[]));
    assert_eq!(r.final_source, FinalSource::Baseline);
    assert_eq!((r.support.change, r.minds_changed.as_ref()), (None, None));
    assert_eq!((r.opinion.len(), r.engagement.rounds.len()), (1, 0));
    assert_eq!(r.engagement.participation, None);
    assert_eq!(headline(&r).support_change, None);
}

#[test]
fn an_unfinished_poll_does_not_speak_for_everyone() {
    let mut d = with_outcomes();
    d.states
        .retain(|s| s.stage != Stage::Final || s.agent_id == "a0");
    let r = compute("s", SimulationStatus::Cancelled, &d).unwrap();
    assert_eq!((r.final_source, r.answered), (FinalSource::LastRound, 4));
    assert_eq!(kinds(&r)[0], WarningKind::Incomplete);
    // Rounds do not ask the outcome questions, so nothing newer than the first answers is
    // known, and those are not passed off as the result.
    let Decision::Choice {
        options,
        top,
        segments,
        ..
    } = &r.decisions[0]
    else {
        panic!()
    };
    assert_eq!((options[1].latest, options[1].change), (None, None));
    assert_eq!(options[1].baseline.count, 3);
    assert_eq!((top.as_ref(), segments[0].total), (None, 0));
    let Decision::Scale {
        mean,
        median,
        baseline_mean,
        change,
        answered,
        distribution,
        ..
    } = &r.decisions[1]
    else {
        panic!()
    };
    assert_eq!((*mean, *median, *change, *answered), (None, None, None, 0));
    assert_eq!(*baseline_mean, Some(4.0));
    assert!(distribution.iter().all(|bin| bin.count == 0));
    assert!(r.segments.iter().all(|s| s.top_decision.is_none()));
    assert_eq!(headline(&r).top_decision, None);
    assert!(!kinds(&r).contains(&WarningKind::NearUnanimous));
}

#[test]
fn a_poll_needs_half_of_the_people() {
    for (answered, source) in [
        (4, FinalSource::Poll),
        (2, FinalSource::Poll),
        (1, FinalSource::LastRound),
        (0, FinalSource::LastRound),
    ] {
        let mut d = data(&[0.0; 4], &[1.0; 4]);
        d.states.retain(|s| {
            s.stage != Stage::Final || s.agent_id[1..].parse::<usize>().unwrap() < answered
        });
        assert_eq!(run(&d).final_source, source, "{answered}");
    }
    // In an odd group, two of five are fewer than half and three are not.
    for (answered, enough) in [(2, false), (3, true)] {
        assert_eq!(super::enough(answered, 5), enough);
        let mut d = data(&[0.0; 5], &[1.0; 5]);
        d.states.retain(|s| {
            s.stage != Stage::Final || s.agent_id[1..].parse::<usize>().unwrap() < answered
        });
        assert_eq!(run(&d).final_source == FinalSource::Poll, enough);
    }
    // Half of the people, not half of those who answered at the start.
    let mut d = data(&[0.0; 6], &[1.0; 6]);
    d.states.retain(|s| match s.stage {
        Stage::Final => s.agent_id == "a0" || s.agent_id == "a1",
        _ => ["a0", "a1", "a2"].contains(&s.agent_id.as_str()),
    });
    assert_eq!(run(&d).final_source, FinalSource::LastRound);
}

#[test]
fn values_no_one_gave_are_left_out() {
    let mut d = data(&[0.5; 4], &[0.5; 4]);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        if s.agent_id == "a0" {
            s.sentiment = Some(-1.0);
            s.emotion = Some(Emotion::Angry);
            s.confidence = Some(0.9);
        } else {
            (s.sentiment, s.emotion, s.confidence) = (None, None, None);
            s.unclear = ["sentiment", "emotion", "confidence"]
                .map(str::to_owned)
                .to_vec();
        }
    }
    let r = run(&d);
    assert_eq!(
        (r.sentiment.mean, r.reliability.mean_confidence),
        (Some(-1.0), Some(0.9))
    );
    let angry = r
        .sentiment
        .emotions
        .iter()
        .find(|e| e.emotion == Emotion::Angry);
    let share = angry.unwrap().share;
    assert_eq!((share.count, share.total), (1, 1));
    // 9 of 4 x (4 + 4) questions. Those of the round do not water it down.
    assert_eq!(r.reliability.unclear_answers, 9);
    let text = &r
        .reliability
        .warnings
        .iter()
        .find(|w| w.kind == WarningKind::UnclearAnswers);
    assert!(text.unwrap().message.starts_with("9 of 32 questions"));
    d.states
        .iter_mut()
        .filter(|s| s.agent_id != "a1")
        .for_each(|s| s.unclear.clear());
    d.states.iter_mut().for_each(|s| s.unclear.truncate(1));
    assert!(!kinds(&run(&d)).contains(&WarningKind::UnclearAnswers));
}

#[test]
fn no_data_is_never_a_number() {
    let mut d = with_outcomes();
    for s in &mut d.states {
        (s.sentiment, s.confidence) = (None, None);
    }
    d.posts = vec![post("p1", 0, 1, None, Some("t1"))];
    d.themes = vec![Theme {
        id: "t1".into(),
        title: "T".into(),
        summary: String::new(),
    }];
    let r = run(&d);
    assert_eq!(
        (
            r.sentiment.mean,
            r.sentiment.baseline_mean,
            &r.sentiment.label
        ),
        (None, None, &None)
    );
    assert_eq!(r.reliability.mean_confidence, None);
    assert!(r.opinion.iter().all(|point| point.mean_sentiment.is_none()));
    assert!(r.segments.iter().all(|segment| segment.sentiment.is_none()));
    assert_eq!(r.themes.items[0].sentiment, None);
    assert!(r.themes.items[0].lean.is_some());
    let short = headline(&r);
    assert_eq!((short.sentiment, short.sentiment_label), (None, None));

    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    assert!(export.contains("| Sentiment | no data | |"), "{export}");
    assert!(export.contains("Mean confidence no data"), "{export}");
    assert!(!export.contains("Mixed (0.00)"), "{export}");

    // A segment nobody is left in has no mean stance either.
    let mut d = data(&[0.5; 2], &[0.5; 2]);
    d.config.population.segments = vec![Segment {
        id: "empty".into(),
        ..Segment::default()
    }];
    assert_eq!(run(&d).segments[0].bands.mean_stance, None);
}

#[test]
fn a_failed_poll_is_not_lost_among_the_steps_that_worked() {
    let mut d = data(&[0.0; 12], &[0.5; 12]);
    d.states.retain(|s| s.stage != Stage::Final);
    d.usage = Usage {
        calls: 104,
        steps: 80,
        failed_calls: 12,
        ..Usage::default()
    };
    d.issues = (0..12)
        .map(|i| Issue {
            phase: Phase::Final,
            round: None,
            agent_id: Some(format!("a{i}")),
            message: "x".into(),
            remote_text: None,
        })
        .collect();
    let r = compute("s", SimulationStatus::Failed, &d).unwrap();
    assert_eq!(
        (
            r.reliability.failed_call_rate,
            r.reliability.failed_poll_rate
        ),
        (0.15, Some(1.0))
    );
    let warning = r.reliability.warnings.iter();
    let warning = warning.clone().find(|w| w.kind == WarningKind::FailedCalls);
    assert!(
        warning.unwrap().message.starts_with(
            "15% of steps got no usable reply from the model, and 100% in the final poll."
        ),
        "{warning:?}"
    );
    // A small poll can fail in a long run without moving the overall rate.
    d.usage.steps = 1000;
    let r = compute("s", SimulationStatus::Failed, &d).unwrap();
    assert!(kinds(&r).contains(&WarningKind::FailedCalls));
    // When every reply is unusable, that is all of them, however many calls it took.
    d.usage = Usage {
        calls: 24,
        steps: 12,
        failed_calls: 12,
        ..Usage::default()
    };
    assert_eq!(run(&d).reliability.failed_call_rate, 1.0);
    // Without a discussion the first answers are the poll.
    let mut d = data(&[0.0; 4], &[]);
    assert_eq!(run(&d).reliability.failed_poll_rate, Some(0.0));
    d.config.rounds = 1;
    assert_eq!(run(&d).reliability.failed_poll_rate, None);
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
fn copying_the_example_is_reported() {
    let mut d = data(&[0.5; 10], &[0.5; 10]);
    let warned = |d: &RunData| kinds(&run(d)).contains(&WarningKind::CopiedExample);
    // 30 answers: two copies are chance, three are not.
    for copies in 0..5 {
        for (i, s) in d.states.iter_mut().enumerate() {
            s.copied_example = i < copies;
        }
        assert_eq!(warned(&d), copies >= 3, "{copies}");
        assert_eq!(run(&d).reliability.copied_examples as usize, copies);
    }
    // One of one is not enough to tell.
    let mut d = data(&[0.5], &[]);
    d.states[0].copied_example = true;
    assert!(!warned(&d));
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

#[test]
fn the_conversation_during_rounds_decides_who_spoke() {
    // Everyone reacts at the start, only supporters go on writing.
    let mut d = data(&[1.0, 1.0, -1.0, -1.0], &[1.0, 1.0, -1.0, -1.0]);
    d.posts = (0..4)
        .map(|i| post(&format!("p{i}"), i, 0, None, None))
        .collect();
    assert_eq!(run(&d).voices.gap, None);
    d.posts.push(post("p9", 0, 1, None, None));
    let gap = run(&d).voices.gap.unwrap();
    assert_eq!((gap.posters.count, gap.posters.total, gap.gap), (1, 1, 0.5));
}

#[test]
fn kept_stances_are_counted() {
    let mut d = data(&[0.0; 4], &[1.0; 4]);
    for s in d
        .states
        .iter_mut()
        .filter(|s| s.stage == Stage::Round)
        .take(3)
    {
        s.kept_stance = true;
    }
    assert_eq!(run(&d).reliability.kept_stances, 3);
}

#[test]
fn agents_missing_from_a_round_keep_their_last_view() {
    let mut d = data(&[1.0, -1.0], &[1.0, 1.0]);
    d.states
        .retain(|s| !(s.stage == Stage::Round && s.agent_id == "a1"));
    d.config.events = vec![Event {
        id: "e".into(),
        round: 1,
        content: "News".into(),
    }];
    let r = run(&d);
    assert_eq!(r.opinion[1].bands.support.count, 1);
    assert_eq!(r.opinion[1].bands.oppose.count, 1);
    assert_eq!(r.opinion[1].events, ["News"]);
    assert_eq!(r.opinion[2].bands.support.count, 2);
}

#[test]
fn reliability_warns_about_weak_runs() {
    let mut d = data(&[0.9, 0.9, 0.9], &[0.9, 0.9, 0.9]);
    d.config.population.size = 10;
    d.usage = Usage {
        calls: 6,
        failed_calls: 2,
        ..Usage::default()
    };
    d.issues = vec![
        Issue {
            phase: Phase::Baseline,
            round: None,
            agent_id: None,
            message: "x".into(),
            remote_text: None,
        };
        30
    ];
    d.posts = (0..4)
        .map(|i| Post {
            content: "I think this is a very good idea for all of us".into(),
            ..post(&format!("p{i}"), i % 3, 0, None, None)
        })
        .collect();
    let r = run(&d);
    assert_eq!(
        (r.reliability.coverage, r.reliability.failed_call_rate),
        (0.3, 0.25)
    );
    assert_eq!(
        (r.reliability.repeated_posts, r.reliability.issues.len()),
        (0.75, 20)
    );
    assert_eq!(
        kinds(&r),
        [
            WarningKind::LowCoverage,
            WarningKind::FailedCalls,
            WarningKind::LowSpread,
            WarningKind::RepetitivePosts,
            WarningKind::MissingAnalysis,
        ]
    );
}

/// `people` who chose from "Yes" and "No" in the last poll: so many of each, then so many
/// without a clear answer, then so many without a reply.
fn split(yes: usize, no: usize, unclear: usize, silent: usize) -> RunData {
    let people = yes + no + unclear + silent;
    let stances: Vec<f64> = (0..people).map(|i| [1.0, 0.0, -1.0][i % 3]).collect();
    let mut d = data(&stances, &stances);
    d.config.outcomes = vec![Outcome {
        id: "buy".into(),
        prompt: "Buy?".into(),
        options: vec!["Yes".into(), "No".into()],
        ..Outcome::default()
    }];
    for i in 0..silent {
        d.issues.push(Issue {
            phase: Phase::Final,
            round: None,
            agent_id: Some(format!("a{}", people - 1 - i)),
            message: "No".into(),
            remote_text: None,
        });
    }
    d.states.retain(|s| {
        s.stage != Stage::Final || s.agent_id[1..].parse::<usize>().unwrap() < people - silent
    });
    for s in &mut d.states {
        let i: usize = s.agent_id[1..].parse().unwrap();
        let answer = match s.stage {
            Stage::Baseline => "No",
            Stage::Final if i < yes => "Yes",
            Stage::Final if i < yes + no => "No",
            Stage::Final => {
                s.unclear = vec!["buy".into()];
                continue;
            }
            _ => continue,
        };
        s.answers = BTreeMap::from([("buy".into(), Answer::Choice(answer.into()))]);
    }
    d
}

fn missing(results: &Results) -> Vec<(Option<&str>, &str)> {
    results
        .reliability
        .warnings
        .iter()
        .filter(|w| w.kind == WarningKind::MissingAnswers)
        .map(|w| (w.outcome_id.as_deref(), w.message.as_str()))
        .collect()
}

#[test]
fn people_without_a_clear_answer_are_counted_beside_the_number() {
    let r = run(&split(13, 0, 9, 2));
    let Decision::Choice {
        options,
        responses,
        baseline_responses,
        ..
    } = &r.decisions[0]
    else {
        panic!()
    };
    // The share keeps its meaning.
    let yes = options[0].latest.unwrap();
    assert_eq!((yes.count, yes.total, yes.share), (13, 13, 1.0));
    let last = Responses {
        asked: 24,
        clear: 13,
        unclear: 9,
        no_reply: 2,
        not_reached: 0,
        in_doubt: true,
    };
    assert_eq!(*responses, Some(last));
    let first = Responses {
        asked: 24,
        clear: 24,
        ..Responses::default()
    };
    assert_eq!(*baseline_responses, Some(first));
    assert_eq!(
        (r.support.responses.clear, r.support.responses.no_reply),
        (22, 2)
    );
    assert_eq!(r.support.baseline_responses, first);
    assert_eq!(
        missing(&r)[1..],
        [(
            Some("buy"),
            "11 of 24 people gave no clear answer to “Buy?” They are left out of the shares, so the real split may differ."
        )]
    );
    // As many support as oppose the statement, so two people could tip it.
    assert_eq!(missing(&r)[0].0, None);
    assert!(!kinds(&r).contains(&WarningKind::NearUnanimous));
    let short = headline(&r);
    assert_eq!(short.top_decision_responses, Some(last));
    assert_eq!(short.support_responses, Some(r.support.responses));

    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    assert!(
        export.contains(
            "Answers in the final poll: 24 asked, 13 clear, 9 unclear, 2 without a reply, so the result is in doubt. First answers: 24 asked, 24 clear, 0 unclear, 0 without a reply."
        ),
        "{export}"
    );
    assert!(!export.contains("there is no result"), "{export}");
    // With everyone's clear answer, agreement is worth a warning again.
    let r = run(&split(24, 0, 0, 0));
    assert!(missing(&r).is_empty());
    assert!(kinds(&r).contains(&WarningKind::NearUnanimous));
}

/// Without a single clear answer there is no share, split or mean, so no text has one.
#[test]
fn nobodys_clear_answer_is_no_result() {
    let mut d = split(0, 0, 9, 2);
    d.config.outcomes.push(Outcome {
        id: "price".into(),
        prompt: "What is it worth?".into(),
        kind: OutcomeKind::Scale,
        scale_min: Some(0.0),
        scale_max: Some(10.0),
        ..Outcome::default()
    });
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        s.stance = None;
        // Something else is clear, so the poll still counts.
        s.confidence = Some(0.5);
        s.unclear = vec!["stance".into(), "buy".into(), "price".into()];
    }
    let r = run(&d);
    assert_eq!(r.final_source, FinalSource::Poll);
    assert_eq!(
        missing(&r),
        [
            (
                None,
                "Nobody gave a clear answer on whether they support the statement, so there is no result for it."
            ),
            (
                Some("buy"),
                "Nobody gave a clear answer to this question, so it has no result: “Buy?”"
            ),
            (
                Some("price"),
                "Nobody gave a clear answer to this question, so it has no result: “What is it worth?”"
            ),
        ]
    );
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    assert_eq!(
        export
            .matches("Answers in the final poll: 11 asked, 0 clear, 9 unclear, 2 without a reply, so there is no result.")
            .count(),
        3,
        "{export}"
    );
    for word in [
        "in doubt",
        "real split",
        "real one",
        "left out of the shares",
    ] {
        assert!(!export.contains(word), "{word}: {export}");
    }

    // Not one answer to anything, from anybody.
    for s in d.states.iter_mut() {
        s.stance = None;
        s.confidence = None;
        s.sentiment = None;
        s.emotion = None;
        s.answers.clear();
        s.unclear = [
            "stance",
            "sentiment",
            "emotion",
            "confidence",
            "buy",
            "price",
        ]
        .map(str::to_owned)
        .to_vec();
    }
    let r = run(&d);
    let said = |kind| {
        (r.reliability.warnings.iter())
            .find(|w| w.kind == kind)
            .map(|w| w.message.as_str())
    };
    assert_eq!(
        said(WarningKind::LowCoverage),
        Some("None of the 11 people gave a clear answer, so there are no final numbers.")
    );
    assert_eq!(
        said(WarningKind::UnclearAnswers),
        Some(
            "None of the 120 questions in the polls got a clear answer, even when asked twice, so there are no numbers for them."
        )
    );

    // Nor is there anything the missing people could explain.
    let setup = crate::model::test_simulation();
    let mut other = setup.clone();
    other.config.factors = vec![crate::model::Factor {
        name: "Price".into(),
        value: "5".into(),
        ..Default::default()
    }];
    let clear = run(&split(5, 5, 0, 0));
    for (theirs, expected) in [
        (
            &clear,
            "Do not use this comparison: the first run’s result is not usable. One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it. The first run’s numbers come from the last round of discussion, the second run’s from its final poll.",
        ),
        (
            &r,
            "Do not use this comparison: neither run’s result is usable. One factor differs, but no one took a clear position on either side, so support cannot be compared. Both runs’ numbers come from the last round of discussion.",
        ),
    ] {
        let found = compare((&setup, &r), (&other, theirs));
        assert_eq!(found.note, expected);
        assert_eq!((found.support.delta, found.differences), (None, 0));
    }
}

#[test]
fn missing_answers_matter_from_a_tenth_or_from_the_lead_on() {
    for (yes, no, unclear, silent, warned) in [
        (18, 0, 1, 1, true),
        (19, 0, 1, 0, false),
        (19, 0, 0, 1, false),
        (20, 19, 1, 0, true),
        (21, 18, 1, 0, false),
        (20, 18, 1, 1, true),
        (18, 20, 1, 1, true),
        (15, 15, 0, 0, false),
    ] {
        let r = run(&split(yes, no, unclear, silent));
        let found = missing(&r).iter().any(|(id, _)| *id == Some("buy"));
        assert_eq!(found, warned, "{yes} {no} {unclear} {silent}");
    }
}

#[test]
fn an_unclear_position_warns_about_the_statement() {
    let mut d = data(&[1.0; 6], &[1.0; 6]);
    for s in &mut d.states {
        if s.agent_id == "a0" {
            s.stance = None;
            s.unclear = vec!["stance".into()];
        }
    }
    let r = run(&d);
    assert_eq!(r.answered, 6);
    assert_eq!(
        (r.support.responses.clear, r.support.responses.unclear),
        (5, 1)
    );
    assert_eq!(
        missing(&r),
        [(
            None,
            "1 of 6 people gave no clear answer on whether they support the statement. They are left out of the shares, so the real split may differ."
        )]
    );
    // What the others share says nothing about how alike all of them are.
    assert!(!kinds(&r).contains(&WarningKind::LowSpread));
    assert_eq!(r.consensus.note, None);
}

#[test]
fn long_runs_do_not_hide_unclear_answers() {
    let mut d = split(10, 0, 30, 0);
    let round: Vec<AgentState> = (d.states.iter())
        .filter(|s| s.stage == Stage::Round)
        .cloned()
        .collect();
    for number in 2..=20 {
        d.states.extend(round.iter().cloned().map(|mut s| {
            s.round = number;
            s.action = Action::Post;
            s
        }));
    }
    d.config.rounds = 20;
    assert!(kinds(&run(&d)).contains(&WarningKind::UnclearAnswers));
}

#[test]
fn nothing_is_made_from_no_answers() {
    // No one took a position before the discussion, everyone does after it.
    let mut d = with_outcomes();
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Baseline) {
        s.stance = None;
        s.answers.clear();
    }
    d.posts = vec![post("p0", 0, 0, None, None), post("p1", 0, 1, None, None)];
    let r = run(&d);
    assert_eq!(r.support.latest.support.count, 3);
    assert_eq!(
        (r.support.change, headline(&r).support_change),
        (None, None)
    );
    assert_eq!(
        (r.minds_changed.as_ref(), r.reliability.baseline_spread),
        (None, None)
    );
    assert!(r.segments.iter().all(|s| s.support_change.is_none()));
    let Decision::Choice { options, .. } = &r.decisions[0] else {
        panic!()
    };
    assert!(
        options
            .iter()
            .all(|o| o.change.is_none() && o.latest.is_some())
    );
    let Decision::Scale { mean, change, .. } = &r.decisions[1] else {
        panic!()
    };
    assert!(mean.is_some() && change.is_none());
    // Posts that were never sorted are not "0 other posts".
    assert_eq!(r.themes.other_posts, None);
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    for line in [
        "| Change in support | no answers | |",
        "| Minds changed | no answers | |",
        "| Start | no answers | no answers | no answers |",
        "Posts were not sorted into themes.",
    ] {
        assert!(export.contains(line), "{line}: {export}");
    }

    // The other way round, and with a quote from before anyone was clear.
    for s in &mut d.states {
        s.stance = None;
        s.answers.clear();
    }
    d.themes = vec![Theme {
        id: "t".into(),
        title: "T".into(),
        summary: String::new(),
    }];
    d.posts[1].theme_id = Some("t".into());
    d.reactions = vec![Reaction {
        agent_id: "a1".into(),
        post_id: "p1".into(),
        round: 1,
        kind: ReactionKind::Agree,
    }];
    let r = run(&d);
    assert_eq!(r.themes.other_posts, Some(1));
    assert_eq!(r.themes.items[0].quotes[0].stance, None);
    assert_eq!(r.voices.top[0].stance, None);
    assert_eq!(r.voices.gap, None);
    for score in [&r.consensus, &r.polarization] {
        assert_eq!(
            (score.score, score.label.as_str()),
            (None, "No clear answers")
        );
        assert_eq!(score.note, None);
    }
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    for line in [
        "| Support | no clear answers |  |",
        "| Consensus | No clear answers | |",
        "| Yes | no clear answers |  | no answers |",
    ] {
        assert!(export.contains(line), "{line}: {export}");
    }
    let one = data(&[1.0; 4], &[1.0; 4]);
    let s = crate::model::test_simulation;
    let both = compare((&s(), &run(&one)), (&s(), &r));
    assert_eq!(both.support.delta, None);
    assert_eq!(both.support_responses.b, Some(r.support.responses));
    let mut other = s();
    other.config.factors = vec![crate::model::Factor {
        name: "Price".into(),
        ..Default::default()
    }];
    let note = compare((&other, &run(&one)), (&s(), &r)).note;
    assert_eq!(
        note,
        "One factor differs, but no one took a clear position on one side, so support cannot be compared."
    );
}

#[test]
fn segments_have_no_change_without_a_discussion() {
    let mut d = with_outcomes();
    d.config.rounds = 0;
    d.states.retain(|s| s.stage == Stage::Baseline);
    let r = run(&d);
    assert_eq!(r.final_source, FinalSource::Baseline);
    assert!(r.segments.iter().all(|s| s.bands.support.total == 2));
    assert!(r.segments.iter().all(|s| s.support_change.is_none()));
}

#[test]
fn a_round_without_anyone_online_has_no_participation() {
    let mut d = data(&[0.5; 3], &[0.5; 3]);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Round) {
        s.action = Action::Idle;
    }
    let r = run(&d);
    assert_eq!(r.engagement.rounds[0].participation, None);
    assert_eq!(r.engagement.participation, None);
}

#[test]
fn a_poll_counts_with_any_clear_answer() {
    let mut d = data(&[0.5; 4], &[0.5; 4]);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        (s.stance, s.sentiment, s.emotion, s.confidence) = (None, None, None, None);
        s.reason = "Hm.".into();
    }
    assert_eq!(run(&d).final_source, FinalSource::LastRound);
    // An open answer, a mood: two of four are enough.
    d.open_answers = vec![OpenAnswer {
        outcome_id: "why".into(),
        agent_id: "a0".into(),
        text: "Because.".into(),
        group: None,
    }];
    d.states.last_mut().unwrap().sentiment = Some(0.0);
    let r = run(&d);
    assert_eq!((r.final_source, r.answered), (FinalSource::Poll, 2));
}

#[test]
fn every_point_has_its_own_agreement() {
    // Apart, then together, then in between.
    let mut d = data(&[1.0, -1.0], &[0.5, 0.5]);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        s.stance = Some(if s.agent_id == "a0" { 0.5 } else { -0.5 });
    }
    let r = run(&d);
    let scores: Vec<_> = r.opinion.iter().map(|p| p.consensus.score).collect();
    assert_eq!(scores, [Some(0.0), Some(1.0), Some(0.5)]);
    assert_eq!(r.opinion[2].consensus, r.consensus);
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    let (_, table) = export
        .split_once("| Point | Support | Neutral | Oppose | Consensus | News |")
        .unwrap();
    let shown: Vec<&str> = (table.lines().skip(2).take(3))
        .map(|row| row.split(" | ").nth(4).unwrap())
        .collect();
    assert_eq!(shown, ["0.00", "1.00", "0.50"], "{export}");

    let r = run(&data(&[0.3; 4], &[]));
    assert_eq!(r.opinion.len(), 1);
    assert_eq!(r.opinion[0].consensus, r.consensus);
}

/// The note on high agreement depends on who gave no clear answer up to that point.
#[test]
fn agreement_at_a_point_looks_at_what_was_known_by_then() {
    let mut d = data(&[1.0; 6], &[1.0; 6]);
    d.config.rounds = 3;
    d.states.retain(|s| s.stage != Stage::Final);
    let again: Vec<_> = (d.states.iter())
        .filter(|s| s.stage == Stage::Round)
        .map(|s| AgentState {
            round: 2,
            ..s.clone()
        })
        .collect();
    d.states.extend(again);
    d.agents.push(agent(6, None));
    let failed = |round| Issue {
        phase: Phase::Rounds,
        round: Some(round),
        agent_id: Some("a6".into()),
        message: "No".into(),
        remote_text: None,
    };
    d.issues = vec![failed(2)];
    let r = run(&d);
    assert_eq!(r.final_source, FinalSource::LastRound);
    let noted: Vec<_> = (r.opinion.iter())
        .map(|p| p.consensus.note.is_some())
        .collect();
    assert_eq!(noted, [true, true, false]);
    assert_eq!(r.opinion[2].consensus, r.consensus);

    // A failure counts from its own round on.
    d.issues = vec![failed(1)];
    let noted: Vec<_> = (run(&d).opinion.iter())
        .map(|p| p.consensus.note.is_some())
        .collect();
    assert_eq!(noted, [true, false, false]);

    // Those who have a view already are not missing, whatever failed later.
    d.issues = vec![Issue {
        agent_id: Some("a5".into()),
        ..failed(2)
    }];
    let r = run(&d);
    assert!(r.opinion.iter().all(|p| p.consensus.note.is_some()));
    assert_eq!(r.support.responses.no_reply, 0);

    // What failed after the last round with views counts for the end, not for the start.
    d.issues = vec![failed(3)];
    let r = run(&d);
    assert!(r.support.responses.in_doubt && r.opinion[1].consensus.note.is_some());
    assert_eq!(r.opinion[2].consensus, r.consensus);
    assert_eq!(r.consensus.note, None);
}

#[test]
fn moods_have_the_limits_of_the_label() {
    let mut d = data(&[0.0; 6], &[0.0; 6]);
    let felt = [
        Some(0.2),
        Some(0.19),
        Some(-0.19),
        Some(-0.2),
        Some(-1.0),
        None,
    ];
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Final) {
        let i: usize = s.agent_id[1..].parse().unwrap();
        s.sentiment = felt[i];
    }
    let mood = run(&d).sentiment;
    let counts = |shares: [Share; 3]| shares.map(|share| (share.count, share.total));
    let latest = [mood.positive, mood.neutral, mood.negative].map(Option::unwrap);
    assert_eq!(counts(latest), [(1, 5), (2, 5), (2, 5)]);
    assert_eq!(latest[0], share(1, 5));
    let first = mood.baseline.unwrap();
    assert_eq!(
        counts([first.positive, first.neutral, first.negative]),
        [(0, 6), (6, 6), (0, 6)]
    );
    for value in [-1.0, -0.6, -0.2, -0.19, 0.0, 0.19, 0.2, 0.6, 1.0] {
        let mut d = data(&[0.0], &[]);
        d.states[0].sentiment = Some(value);
        let mood = run(&d).sentiment;
        let expected = match mood.label.as_deref().unwrap() {
            "Positive" | "Very positive" => [1, 0, 0],
            "Mixed" => [0, 1, 0],
            _ => [0, 0, 1],
        };
        let shares = [mood.positive, mood.neutral, mood.negative];
        assert_eq!(shares.map(|share| share.unwrap().count), expected);
    }
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &run(&d));
    for row in [
        "| Sentiment: positive | 1 of 5 (20%) |",
        "| Sentiment: neutral | 2 of 5 (40%) |",
        "| Sentiment: negative | 2 of 5 (40%) |",
    ] {
        assert!(export.contains(row), "{row} is missing from\n{export}");
    }
    // No one says how they feel at the end, then at the start.
    for (stage, now, before) in [(Stage::Final, false, true), (Stage::Baseline, true, false)] {
        let mut d = data(&[0.0; 3], &[0.0; 3]);
        for s in d.states.iter_mut().filter(|s| s.stage == stage) {
            s.sentiment = None;
        }
        let mood = run(&d).sentiment;
        for share in [mood.positive, mood.neutral, mood.negative] {
            assert_eq!(share.is_some(), now);
        }
        assert_eq!(mood.baseline.is_some(), before);
    }
}

/// Ten people with a post each. `(post, replies, agrees, disagrees)` from people 10 and up.
fn responded(posts: &[(usize, usize, usize, usize)]) -> RunData {
    let people = 20;
    let mut d = data(&vec![0.0; people], &vec![0.0; people]);
    d.posts = (0..10)
        .map(|i| Post {
            seq: i + 1,
            ..post(&format!("p{i}"), i as usize, 0, None, None)
        })
        .collect();
    for &(to, replies, agrees, disagrees) in posts {
        let parent = format!("p{to}");
        for i in 0..replies {
            let id = format!("r{to}-{i}");
            d.posts.push(Post {
                seq: 100,
                ..post(&id, 10 + i, 1, Some(&parent), None)
            });
        }
        let kinds = [
            (agrees, ReactionKind::Agree),
            (disagrees, ReactionKind::Disagree),
        ];
        for (many, kind) in kinds {
            for i in 0..many {
                d.reactions.push(Reaction {
                    agent_id: format!("a{}", 10 + i),
                    post_id: parent.clone(),
                    round: 1,
                    kind,
                });
            }
        }
    }
    d
}

#[test]
fn voices_have_their_part_of_all_responses() {
    let all: Vec<_> = (0..10).map(|i| (i, 1, 0, 0)).collect();
    let voices = run(&responded(&all)).voices.top;
    assert_eq!(voices.len(), 8);
    // The two who are not listed count as well.
    assert!(voices.iter().all(|voice| voice.share == 0.1));
    let order: Vec<_> = voices.iter().map(|v| v.agent_id.as_str()).collect();
    assert_eq!(order, ["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7"]);

    let voices = run(&responded(&[(4, 1, 1, 0), (2, 0, 0, 2)])).voices.top;
    let shares: Vec<_> = voices.iter().map(|v| (v.score, v.share)).collect();
    assert_eq!(shares, [(3.0, 0.75), (1.0, 0.25)]);
    // People of one name keep their order.
    let mut d = responded(&all);
    for agent in &mut d.agents {
        agent.name = "Sam".into();
    }
    d.agents.reverse();
    assert_eq!(run(&d).voices.top[0].agent_id, "a0");
    assert!(run(&responded(&[])).voices.top.is_empty());
}

#[test]
fn notable_posts_have_a_reason_that_holds() {
    use NotableReason::{MostAgreement, MostDisagreement, MostReplies, NextByScore};
    let chosen = |d: &RunData| -> Vec<(String, NotableReason)> {
        (run(d).notable_posts.into_iter())
            .map(|post| (post.post_id, post.reason))
            .collect()
    };
    let expect = |posts: &[(usize, usize, usize, usize)], expected: &[(&str, NotableReason)]| {
        let found = chosen(&responded(posts));
        let found: Vec<_> = found.iter().map(|(id, r)| (id.as_str(), *r)).collect();
        assert_eq!(found, expected, "{posts:?}");
    };
    expect(&[], &[]);
    // The order is that of the reasons, not of the scores.
    expect(
        &[
            (1, 0, 0, 3),
            (2, 0, 9, 0),
            (3, 2, 0, 0),
            (4, 1, 3, 0),
            (5, 1, 1, 0),
            (6, 1, 0, 0),
        ],
        &[
            ("p3", MostReplies),
            ("p2", MostAgreement),
            ("p1", MostDisagreement),
            ("p4", NextByScore),
            ("p5", NextByScore),
        ],
    );
    // One post leads in everything: the others did not get the most of anything.
    expect(
        &[(7, 3, 3, 3), (1, 0, 2, 0), (2, 0, 0, 1)],
        &[
            ("p7", MostReplies),
            ("p1", NextByScore),
            ("p2", NextByScore),
        ],
    );
    // Level with a post that is listed already, so this one has the most as well.
    expect(
        &[(7, 3, 2, 0), (1, 0, 2, 0)],
        &[("p7", MostReplies), ("p1", MostAgreement)],
    );
    // Among equals the higher score goes first, then the earlier post.
    expect(
        &[(1, 1, 0, 0), (5, 1, 1, 0)],
        &[("p5", MostReplies), ("p1", NextByScore)],
    );
    expect(
        &[(5, 1, 0, 0), (1, 1, 0, 0)],
        &[("p1", MostReplies), ("p5", NextByScore)],
    );

    // Responses to oneself do not count.
    let mut d = responded(&[]);
    d.posts.push(post("own", 0, 1, Some("p0"), None));
    assert!(chosen(&d).is_empty());

    // It says who wrote it and what they thought then.
    let mut d = responded(&[(3, 1, 2, 1)]);
    for s in d.states.iter_mut().filter(|s| s.agent_id == "a3") {
        s.stance = Some(if s.stage == Stage::Baseline {
            -0.5
        } else {
            1.0
        });
    }
    let r = run(&d);
    assert_eq!(
        r.notable_posts,
        [NotablePost {
            post_id: "p3".into(),
            reason: MostReplies,
            agent_id: "a3".into(),
            agent_name: "Agent 3".into(),
            occupation: "Baker".into(),
            round: 0,
            text: d.posts[3].content.clone(),
            stance: Some(-0.5),
            replies: 1,
            agrees: 2,
            disagrees: 1,
        }]
    );
    let export = crate::report::export::markdown(&crate::model::test_simulation(), &r);
    for part in [
        "| Agent 3, Baker | 100% | 1 | 2 | 1 | 1.00 |",
        "Most replies: 1 replies, 2 agree, 1 disagree.",
        "(Agent 3, Baker, first reaction)",
        "| Sentiment: neutral | 20 of 20 (100%) |",
        "| Point | Support | Neutral | Oppose | Consensus | News |",
    ] {
        assert!(export.contains(part), "{part} is missing from\n{export}");
    }
}

/// The flag on the counts, the warning and the headline are one verdict.
#[test]
fn the_flag_and_the_warning_never_disagree() {
    let mut seen = [0; 2];
    for yes in 0..8 {
        for no in 0..8 {
            for unclear in 0..4 {
                for silent in 0..2 {
                    if yes + no + unclear == 0 {
                        continue;
                    }
                    let r = run(&split(yes, no, unclear, silent));
                    let warned = |id| missing(&r).iter().any(|(about, _)| *about == id);
                    let Decision::Choice { responses, .. } = &r.decisions[0] else {
                        panic!()
                    };
                    if let Some(responses) =
                        responses.filter(|_| r.final_source == FinalSource::Poll)
                    {
                        // Recomputed from what was put in.
                        let (asked, left_out) = (yes + no + unclear + silent, unclear + silent);
                        let expected = left_out > 0
                            && (left_out * 10 >= asked || left_out >= yes.abs_diff(no));
                        assert_eq!(
                            responses.in_doubt, expected,
                            "{yes} {no} {unclear} {silent}"
                        );
                        seen[usize::from(expected)] += 1;
                    }
                    let flag = responses.is_some_and(|responses| responses.in_doubt);
                    assert_eq!(flag, warned(Some("buy")));
                    let support = r.support.responses;
                    assert_eq!(support.in_doubt, warned(None));
                    let short = headline(&r);
                    assert_eq!(short.support_responses, Some(support));
                    assert!(
                        short
                            .top_decision_responses
                            .is_none_or(|top| top.in_doubt == flag)
                    );
                }
            }
        }
    }
    assert!(seen.iter().all(|times| *times > 20), "{seen:?}");
}

#[test]
fn first_answers_have_a_verdict_of_their_own() {
    let mut d = split(24, 0, 0, 0);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Baseline) {
        // Three gave no answer, and the rest are two apart.
        let i: usize = s.agent_id[1..].parse().unwrap();
        s.answers = match i {
            0..3 => BTreeMap::new(),
            _ => BTreeMap::from([(
                "buy".into(),
                Answer::Choice(if i.is_multiple_of(2) { "Yes" } else { "No" }.into()),
            )]),
        };
        s.stance = (i > 2).then_some(1.0);
    }
    let r = run(&d);
    let Decision::Choice {
        responses,
        baseline_responses,
        ..
    } = &r.decisions[0]
    else {
        panic!()
    };
    assert!(!responses.unwrap().in_doubt && baseline_responses.unwrap().in_doubt);
    assert!(r.support.baseline_responses.in_doubt);
    // Three of 24 are over a tenth. Two of 24 are not, and only the gap can tell.
    let mut d = split(24, 0, 0, 0);
    for s in d.states.iter_mut().filter(|s| s.stage == Stage::Baseline) {
        let i: usize = s.agent_id[1..].parse().unwrap();
        s.stance = (i > 1).then_some(if i.is_multiple_of(2) { 1.0 } else { -1.0 });
        s.answers = match i {
            0..2 => BTreeMap::new(),
            _ => BTreeMap::from([("buy".into(), Answer::Choice(["Yes", "No"][i % 2].into()))]),
        };
    }
    let r = run(&d);
    let Decision::Choice {
        baseline_responses, ..
    } = &r.decisions[0]
    else {
        panic!()
    };
    assert!(baseline_responses.unwrap().in_doubt && r.support.baseline_responses.in_doubt);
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

#[test]
fn stored_headlines_without_a_verdict_lose_their_counts_only() {
    let now = headline(&run(&split(24, 0, 0, 0)));
    let text = serde_json::to_string(&now).unwrap();
    assert_eq!(Headline::stored(&text).as_ref(), Some(&now));
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    for key in ["supportResponses", "topDecisionResponses"] {
        old[key].as_object_mut().unwrap().remove("inDoubt").unwrap();
    }
    let expected = Headline {
        support_responses: None,
        top_decision_responses: None,
        ..now
    };
    assert_eq!(Headline::stored(&old.to_string()).as_ref(), Some(&expected));
    // From before the row said whether the result can be used: not known, which is not "yes".
    assert_eq!(expected.unusable, Some(false));
    old.as_object_mut().unwrap().remove("unusable").unwrap();
    let expected = Headline {
        unusable: None,
        ..expected
    };
    assert_eq!(Headline::stored(&old.to_string()).as_ref(), Some(&expected));
    // From before anything was counted.
    for key in ["supportResponses", "topDecisionResponses"] {
        old.as_object_mut().unwrap().remove(key);
    }
    assert_eq!(Headline::stored(&old.to_string()), Some(expected));
    assert_eq!(Headline::stored("{}"), None);
}

/// A mean and free text have no gap between options, so only the tenth counts.
#[test]
fn scales_and_open_questions_are_in_doubt_from_a_tenth_on() {
    for (left_out, expected) in [(0, false), (1, false), (2, true)] {
        let mut d = data(&[1.0; 20], &[]);
        d.config.outcomes = [("trust", OutcomeKind::Scale), ("why", OutcomeKind::Open)]
            .map(|(id, kind)| Outcome {
                id: id.into(),
                kind,
                ..Outcome::default()
            })
            .to_vec();
        for s in d.states.iter_mut().skip(left_out) {
            s.answers = BTreeMap::from([("trust".into(), Answer::Scale(5.0))]);
            d.open_answers.push(OpenAnswer {
                outcome_id: "why".into(),
                agent_id: s.agent_id.clone(),
                text: "Taste".into(),
                group: None,
            });
        }
        let r = run(&d);
        for decision in &r.decisions {
            let (Decision::Scale {
                responses,
                baseline_responses,
                ..
            }
            | Decision::Open {
                responses,
                baseline_responses,
                ..
            }) = decision
            else {
                panic!()
            };
            assert_eq!(responses.unwrap().in_doubt, expected, "{left_out}");
            assert_eq!(baseline_responses, responses);
        }
        assert_eq!(missing(&r).len(), if expected { 2 } else { 0 });
    }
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

/// Somebody can fail in a round and still have a view from before.
#[test]
fn a_person_who_failed_once_is_counted_once() {
    let mut d = data(&[1.0; 6], &[1.0; 6]);
    d.states.retain(|s| s.stage != Stage::Final);
    d.states
        .retain(|s| s.stage != Stage::Round || s.agent_id != "a0");
    d.issues.push(Issue {
        phase: Phase::Rounds,
        round: Some(1),
        agent_id: Some("a0".into()),
        message: "No reply".into(),
        remote_text: None,
    });
    let r = compute("s", SimulationStatus::Cancelled, &d).unwrap();
    assert_eq!(r.final_source, FinalSource::LastRound);
    let counts = r.support.responses;
    assert_eq!((counts.asked, counts.clear, counts.no_reply), (6, 6, 0));
}

#[test]
fn a_confidence_alone_is_an_answer() {
    let mut only = state(0, Stage::Final, 1, 0.0);
    (only.stance, only.sentiment, only.emotion) = (None, None, None);
    assert!(usable(&only, false));
    only.confidence = None;
    assert!(!usable(&only, false));
    assert!(usable(&only, true));
}
