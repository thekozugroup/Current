//! Where people stand: support, agreement, polarization and mood.

use super::*;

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
        "| Sentiment: positive | 1 of 5 (20%) (in doubt) |",
        "| Sentiment: neutral | 2 of 5 (40%) (in doubt) |",
        "| Sentiment: negative | 2 of 5 (40%) (in doubt) |",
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
