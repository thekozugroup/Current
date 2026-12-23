//! Which answers a result is made of, and the warnings about a run.

use super::*;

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
