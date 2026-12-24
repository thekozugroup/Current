//! The words for a number and the warnings change exactly where `docs/metrics.md` says. Each
//! limit has a value just inside and one just outside.

use super::*;

/// People without a discussion, so that every answer counts as it is.
fn group(stances: &[f64]) -> Results {
    run(&data(stances, &[]))
}

#[test]
fn every_label_ends_where_the_next_one_begins() {
    // Two people as far from the middle as each other: the spread is that distance.
    for (spread, label) in [
        (0.0, "Strong agreement"),
        (0.199, "Strong agreement"),
        (0.201, "Broad agreement"),
        (0.399, "Broad agreement"),
        (0.401, "Mixed views"),
        (0.599, "Mixed views"),
        (0.601, "Divided"),
        (1.0, "Divided"),
    ] {
        let score = group(&[spread, -spread]).consensus;
        assert_eq!(score.label, label, "agreement {:?}", score.score);
    }

    // So many of ten on each side, as far from the middle as each other.
    for (each, stance, label) in [
        (0, 0.0, "Low"),
        (2, 0.62, "Low"),
        (2, 0.63, "Some"),
        (5, 0.299, "Some"),
        (5, 0.301, "High"),
        (5, 0.599, "High"),
        (5, 0.601, "Two camps"),
        (5, 1.0, "Two camps"),
    ] {
        let mut stances = vec![0.0; 10 - 2 * each];
        stances.extend(vec![stance; each]);
        stances.extend(vec![-stance; each]);
        let score = group(&stances).polarization;
        assert_eq!(score.label, label, "polarization {:?}", score.score);
    }

    for (sentiment, label) in [
        (-1.0, "Very negative"),
        (-0.6, "Very negative"),
        (-0.599, "Negative"),
        (-0.2, "Negative"),
        (-0.199, "Mixed"),
        (0.199, "Mixed"),
        (0.2, "Positive"),
        (0.599, "Positive"),
        (0.6, "Very positive"),
        (1.0, "Very positive"),
    ] {
        let label = Some(label.to_owned());
        assert_eq!(group(&[sentiment; 2]).sentiment.label, label, "{sentiment}");
    }

    for (stance, band) in [
        (-0.201, "oppose"),
        (-0.2, "neutral"),
        (0.2, "neutral"),
        (0.201, "support"),
    ] {
        let bands = group(&[stance]).support.latest;
        let counts = ["support", "neutral", "oppose"].map(|name| u32::from(name == band));
        assert_eq!(
            [&bands.support, &bands.neutral, &bands.oppose].map(|share| share.count),
            counts,
            "{stance}"
        );
    }
}

#[test]
fn segments_under_ten_people_show_counts() {
    for (people, counts_only) in [(9, true), (10, false)] {
        let mut d = data(&vec![0.5; people], &[]);
        d.config.population.segments = vec![Segment {
            id: "x".into(),
            ..Segment::default()
        }];
        for agent in &mut d.agents {
            agent.segment_id = Some("x".into());
        }
        assert_eq!(run(&d).segments[0].counts_only, counts_only, "{people}");
    }
}

/// So many people, half of them for it and half against it, with nothing to warn about.
fn plain(people: usize) -> RunData {
    let stances: Vec<f64> = (0..people).map(|i| [1.0, -1.0][i % 2]).collect();
    data(&stances, &[])
}

/// So many of them asked in vain in the only poll.
fn failed_in_poll(people: usize, failed: usize) -> RunData {
    let mut d = plain(people);
    d.states.truncate(people - failed);
    d.issues = (people - failed..people)
        .map(|i| Issue {
            phase: Phase::Baseline,
            round: None,
            agent_id: Some(format!("a{i}")),
            message: "No".into(),
            remote_text: None,
        })
        .collect();
    d
}

/// Posts that have nothing in common, then so many that repeat the first one.
fn repeating(different: u8, repeated: usize) -> RunData {
    let mut d = plain(10);
    let texts = (0..different).map(|i| char::from(b'a' + i).to_string().repeat(20));
    let again = std::iter::repeat_n("a".repeat(20), repeated);
    d.posts = (texts.chain(again).enumerate())
        .map(|(i, content)| Post {
            content,
            ..post(&format!("p{i}"), i, 0, None, None)
        })
        .collect();
    d
}

#[test]
fn every_warning_begins_at_its_limit() {
    use WarningKind::{
        CopiedExample, FailedCalls, LowCoverage, LowSpread, NearUnanimous, RepetitivePosts,
        UnclearAnswers,
    };
    let planned = |people, planned| {
        let mut d = plain(people);
        d.config.population.size = planned;
        d
    };
    let copied = |people, copies| {
        let mut d = plain(people);
        for s in d.states.iter_mut().take(copies) {
            s.copied_example = true;
        }
        d
    };
    // Four questions each.
    let unclear = |people, questions| {
        let mut d = plain(people);
        for s in d.states.iter_mut().take(questions) {
            s.unclear = vec!["confidence".into()];
        }
        d
    };
    let failed_steps = |failed_calls| {
        let mut d = plain(10);
        (d.usage.steps, d.usage.failed_calls) = (1000, failed_calls);
        d
    };
    let spread = |by: f64| data(&[by, -by], &[]);
    for (what, kind, inside, outside) in [
        (
            "coverage",
            LowCoverage,
            planned(799, 1000),
            planned(80, 100),
        ),
        (
            "a tenth of copies",
            CopiedExample,
            copied(20, 2),
            copied(21, 2),
        ),
        ("two copies", CopiedExample, copied(4, 2), copied(4, 1)),
        (
            "a twentieth unclear",
            UnclearAnswers,
            unclear(20, 5),
            unclear(20, 4),
        ),
        ("steps", FailedCalls, failed_steps(101), failed_steps(100)),
        (
            "the poll",
            FailedCalls,
            failed_in_poll(99, 10),
            failed_in_poll(100, 10),
        ),
        ("the spread", LowSpread, spread(0.1499), spread(0.15)),
        ("two people", LowSpread, spread(0.0), data(&[0.0], &[])),
        (
            "a fifth of posts",
            RepetitivePosts,
            repeating(19, 5),
            repeating(20, 5),
        ),
        (
            "nearly everyone",
            NearUnanimous,
            split(19, 1, 0, 0),
            split(18, 1, 0, 0),
        ),
        (
            "two of two",
            NearUnanimous,
            split(2, 0, 0, 0),
            split(1, 0, 0, 0),
        ),
    ] {
        assert!(kinds(&run(&inside)).contains(&kind), "{what}, inside");
        let outside = kinds(&run(&outside));
        assert!(!outside.contains(&kind), "{what}, outside: {outside:?}");
    }
}
