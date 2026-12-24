//! The results of small runs that are made by hand. Each subject has its own file. Here is what
//! they share, and what is about all numbers at once.

mod comparison;
mod conversation;
mod decisions;
mod export;
mod limits;
mod noise;
mod position;
mod reliability;
mod unanswered;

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

fn missing(results: &Results) -> Vec<(Option<&str>, &str)> {
    results
        .reliability
        .warnings
        .iter()
        .filter(|w| w.kind == WarningKind::MissingAnswers)
        .map(|w| (w.outcome_id.as_deref(), w.message.as_str()))
        .collect()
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
fn no_rounds_means_no_change_to_report() {
    let r = run(&data(&[1.0, 0.0, -1.0], &[]));
    assert_eq!(r.final_source, FinalSource::Baseline);
    assert_eq!((r.support.change, r.minds_changed.as_ref()), (None, None));
    assert_eq!((r.opinion.len(), r.engagement.rounds.len()), (1, 0));
    assert_eq!(r.engagement.participation, None);
    assert_eq!(headline(&r).support_change, None);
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
