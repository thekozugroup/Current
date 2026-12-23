use std::collections::HashSet;

use super::*;
use crate::{engine, metrics::Decision, model::Band};

fn script() -> Script {
    serde_json::from_str(include_str!("co-op.json")).unwrap()
}

#[test]
fn matches_what_the_engine_would_have_asked() {
    let data = build(script()).unwrap();
    let estimate = engine::estimate(&data.config, Vec::new());
    for segment in &estimate.segments {
        let members = data
            .agents
            .iter()
            .filter(|agent| agent.segment_id.as_ref() == Some(&segment.segment_id))
            .count();
        assert_eq!(members as u32, segment.size, "{}", segment.name);
    }
    for round in 1..=6 {
        let active = data
            .states
            .iter()
            .filter(|s| s.stage == Stage::Round && s.round == round && s.action != Action::Idle)
            .count() as u32;
        let expected = if round == 3 {
            28
        } else {
            estimate.active_per_round
        };
        assert_eq!(active, expected, "round {round}");
    }
}

#[test]
fn turns_are_coherent() {
    let script = script();
    let mut stance: HashMap<&str, f64> = script
        .people
        .iter()
        .map(|person| (person.key.as_str(), person.start.stance))
        .collect();
    let mut reacted = HashSet::new();
    for turns in &script.rounds {
        for turn in turns {
            let needs_target = matches!(
                turn.action,
                Action::Reply | Action::Agree | Action::Disagree
            );
            assert_eq!(turn.target.is_some(), needs_target, "{}", turn.agent);
            let writes = matches!(turn.action, Action::Post | Action::Reply);
            assert_eq!(turn.text.is_some(), writes, "{}", turn.agent);
            if let Some(target) = &turn.target {
                assert!(!target.starts_with(&turn.agent), "{target}");
                assert!(writes || reacted.insert((&turn.agent, target)), "{target}");
            }
            if let Some(new) = turn.stance {
                assert!(
                    turn.reason.is_some(),
                    "{} changed without a reason",
                    turn.agent
                );
                assert_ne!(stance.insert(&turn.agent, new), Some(new), "{}", turn.agent);
            }
        }
    }
    let text = include_str!("co-op.json");
    assert!(!text.contains(['!', '\u{2014}', '\u{2013}']));
}

#[test]
fn the_report_matches_the_numbers() {
    let data = build(script()).unwrap();
    let results = metrics::compute("s", SimulationStatus::Completed, &data).unwrap();
    let support: Vec<u32> = results
        .opinion
        .iter()
        .map(|p| p.bands.support.count)
        .collect();
    assert_eq!(support, [10, 9, 7, 13, 14, 15, 15, 16]);
    let of = |id: &str| {
        let segment = results.segments.iter().find(|s| s.id == id).unwrap();
        (segment.bands.support.count, segment.size)
    };
    assert_eq!((of("parents"), of("older")), ((7, 8), (2, 8)));

    let report = results.report.as_ref().unwrap();
    for claim in [
        "10 of 28 supported",
        "fell to 7 of 28",
        "rose to 13 of 28",
        "16 of 28 in the private final poll",
    ] {
        assert!(report.summary.contains(claim), "{claim}");
    }
    assert!(report.findings[1].detail.contains("from 7 to 13 of 28"));
    assert!(report.findings[2].detail.contains("7 of 8 busy parents"));
    assert!(
        report.findings[2]
            .detail
            .contains("2 of 8 long-time older members")
    );
    assert!(report.findings.iter().all(|f| !f.evidence.is_empty()));

    // Named in the findings as having switched sides.
    for (name, round, before, after) in [
        ("Freya Holt", 2, Band::Support, Band::Oppose),
        ("Jonas Weber", 2, Band::Support, Band::Neutral),
        ("Liam Carter", 3, Band::Oppose, Band::Support),
        ("Amira Haddad", 3, Band::Oppose, Band::Support),
        ("Grace Lindqvist", 3, Band::Oppose, Band::Support),
    ] {
        let id = &data.agents.iter().find(|a| a.name == name).unwrap().id;
        let band = |round| {
            let state = data
                .states
                .iter()
                .find(|s| s.stage == Stage::Round && s.round == round && s.agent_id == *id);
            Band::of(state.unwrap().stance.unwrap())
        };
        assert_eq!((band(round - 1), band(round)), (before, after), "{name}");
    }
}

#[test]
fn metrics_have_something_to_show() {
    let data = build(script()).unwrap();
    let results = metrics::compute("s", SimulationStatus::Completed, &data).unwrap();
    let minds = results.minds_changed.as_ref().unwrap();
    assert_eq!((minds.changed.count, minds.noise.unwrap().count), (9, 2));
    // The headline says that support recovered, so the numbers have to show it.
    assert_eq!(minds.detectable, Some(true));
    assert_eq!(results.support.change_beyond_noise, Some(true));
    assert_eq!(results.sentiment.change_beyond_noise, Some(true));
    assert_eq!(results.themes.items.len(), 6);
    assert!(
        results
            .themes
            .items
            .iter()
            .all(|theme| theme.quotes.len() == 3)
    );
    let leans: Vec<f64> = results
        .themes
        .items
        .iter()
        .map(|theme| theme.lean.unwrap())
        .collect();
    assert!(
        leans.iter().any(|l| *l > 0.2) && leans.iter().any(|l| *l < 0.0),
        "{leans:?}"
    );
    assert_eq!(results.voices.top.len(), 8);
    assert_eq!(results.notable_posts.len(), 5);
    assert_eq!(results.reliability.warnings, []);
    match &results.decisions[..] {
        [
            Decision::Choice { top, .. },
            Decision::Scale {
                mean: Some(mean),
                baseline_mean: Some(before),
                change_beyond_noise: Some(true),
                ..
            },
            Decision::Open {
                groups, ungrouped, ..
            },
        ] => {
            assert_eq!(top.as_deref(), Some("Keep shopping there"));
            assert!(mean > before);
            assert_eq!((groups.len(), ungrouped.len()), (5, 1));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn loading_twice_keeps_one_copy() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let first = load(&store).unwrap();
    let second = load(&store).unwrap();
    assert!(first.created && !second.created);
    assert_eq!(first.simulation_id, second.simulation_id);
    assert_eq!(store.spaces().unwrap().len(), 1);
    let stored = store.run_data(&first.simulation_id).unwrap();
    assert_eq!((stored.agents.len(), stored.posts.len()), (28, 80));
    let simulation = store.simulation(&first.simulation_id).unwrap();
    assert!(simulation.sample);
    let headline = simulation.headline.unwrap();
    assert_eq!((headline.support.count, headline.support.total), (16, 28));
}
