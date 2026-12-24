//! People without a clear answer: counted beside each number, and never guessed.

use super::*;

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
        // Of what nobody answered. The mood that some gave is in doubt.
        "0 clear, 9 unclear, 2 without a reply, so the result is in doubt",
        "clear answers (in doubt)",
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

#[test]
fn a_confidence_alone_is_an_answer() {
    let mut only = state(0, Stage::Final, 1, 0.0);
    (only.stance, only.sentiment, only.emotion) = (None, None, None);
    assert!(usable(&only, false));
    only.confidence = None;
    assert!(!usable(&only, false));
    assert!(usable(&only, true));
}
