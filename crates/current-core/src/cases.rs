//! Small runs written by hand, and what the engine makes of them.
//!
//! The interface's tests work out results by themselves. `tests/results/engine-cases.json` has
//! runs that both sides can read, and `engine-results.json` beside it what the engine says, so
//! that the two can be compared. `cargo run -p current-core --example engine_results` writes
//! the second file.

use std::{collections::BTreeMap, fmt::Write as _};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    metrics::{self, Results},
    model::{
        Action, Agent, AgentState, Answer, Emotion, Factor, Issue, OpenAnswer, Outcome, Phase,
        Population, Post, PostKind, Reaction, ReactionKind, Segment, Simulation, SimulationConfig,
        SimulationStatus, Stage, Theme, Usage, nothing_in_it,
    },
    report::Report,
    storage::RunData,
};

/// The whole file. `docs/development.md` describes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Cases {
    runs: Vec<Case>,
    /// Two runs by name.
    comparisons: Vec<(String, String)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Case {
    name: String,
    status: SimulationStatus,
    /// How many there are, when the run ended before it asked all of them for a first answer.
    people: Option<usize>,
    /// How many the setup asked for, when not all of them could be made up.
    planned: Option<u32>,
    /// How many people each segment has, in the order of the people.
    #[serde(default)]
    segments: Vec<usize>,
    #[serde(default)]
    factors: Vec<Factor>,
    #[serde(default)]
    outcomes: Vec<Outcome>,
    /// Rounds that were planned.
    #[serde(default)]
    planned_rounds: u32,
    /// Not known when left out. A comparison says whether two runs had the same.
    seed: Option<u32>,
    first: Moment,
    /// The first answers once more.
    again: Option<Moment>,
    #[serde(default)]
    rounds: Vec<Moment>,
    last: Option<Moment>,
    #[serde(default)]
    themes: Vec<String>,
    #[serde(default)]
    posts: Vec<Written>,
    #[serde(default)]
    reactions: Vec<Reacted>,
    #[serde(default)]
    open: Vec<Told>,
    #[serde(default)]
    steps: u32,
    #[serde(default)]
    failed_steps: u32,
    #[serde(default)]
    report: bool,
}

/// What everybody answered at one time, by the place of the person. Nobody asked those for
/// whom there is no place.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Moment {
    /// Null for an answer that was not clear.
    stances: Vec<Option<Given>>,
    /// As the stances when left out.
    moods: Option<Vec<Option<f64>>>,
    /// Neutral when left out.
    emotions: Option<Vec<Option<Emotion>>>,
    /// 0.6 when left out.
    confidence: Option<Vec<Option<f64>>>,
    /// By the id of a `choice` or `scale`. Left out counts as not clear.
    #[serde(default)]
    answers: BTreeMap<String, Vec<Option<Answer>>>,
    /// In a round. `pass` when left out.
    actions: Option<Vec<Action>>,
    /// The places of those who repeated the example of the prompt.
    #[serde(default)]
    copied: Vec<usize>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Given {
    Stance(f64),
    Missing(NoReply),
}

/// Did not reply. Only in a poll.
#[derive(Clone, Copy, Deserialize)]
enum NoReply {
    #[serde(rename = "no reply")]
    NoReply,
}

/// People, posts and themes are named by their place, counted from 0.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    by: usize,
    round: u32,
    /// The post it replies to.
    to: Option<usize>,
    /// Null for one that fits none.
    theme: Option<usize>,
    #[serde(default)]
    unsorted: bool,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Reacted {
    by: usize,
    round: u32,
    to: usize,
    kind: ReactionKind,
}

/// An answer to an `open` outcome.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Told {
    outcome: String,
    by: usize,
    text: String,
    /// Null for one that fits none.
    group: Option<String>,
    #[serde(default)]
    unsorted: bool,
}

fn person(at: usize) -> String {
    format!("person-{}", at + 1)
}

fn post(at: usize) -> String {
    format!("post-{}", at + 1)
}

fn theme(at: usize) -> String {
    format!("theme-{}", at + 1)
}

/// The same report for every run that has one: nothing in it is worked out.
fn written() -> Report {
    Report {
        headline: "What people think".to_owned(),
        summary: String::new(),
        findings: Vec::new(),
        risks: Vec::new(),
        recommendations: Vec::new(),
        confidence_note: String::new(),
        left_out: 0,
    }
}

impl Case {
    fn config(&self) -> SimulationConfig {
        SimulationConfig {
            factors: self.factors.clone(),
            population: Population {
                size: (self.planned).unwrap_or(self.people() as u32),
                segments: (1..=self.segments.len())
                    .map(|number| Segment {
                        id: format!("segment-{number}"),
                        name: format!("Segment {number}"),
                        ..Segment::default()
                    })
                    .collect(),
            },
            outcomes: self.outcomes.clone(),
            rounds: self.planned_rounds,
            seed: self.seed,
            ..SimulationConfig::default()
        }
    }

    /// Every list about the people of a moment has to be as long as its stances.
    fn check(&self) -> Result<(), String> {
        let polls = [Some(&self.first), self.again.as_ref(), self.last.as_ref()];
        for moment in polls.into_iter().flatten().chain(&self.rounds) {
            for (list, length) in moment.lengths() {
                let people = moment.stances.len();
                if length != people {
                    let name = &self.name;
                    return Err(format!(
                        "“{list}” in “{name}” has {length} entries for {people} people"
                    ));
                }
            }
        }
        Ok(())
    }

    fn people(&self) -> usize {
        self.people.unwrap_or(self.first.stances.len())
    }

    fn agents(&self) -> Vec<Agent> {
        let segments = (1..).zip(&self.segments);
        let mut segments = segments
            .flat_map(|(number, people)| vec![format!("segment-{number}"); *people])
            .map(Some)
            .chain(std::iter::repeat(None));
        (0..self.people())
            .map(|at| Agent {
                id: person(at),
                name: format!("Person {}", at + 1),
                age: 40,
                occupation: "Baker".to_owned(),
                location: String::new(),
                traits: Vec::new(),
                bio: String::new(),
                influence: 0.5,
                activity: 0.5,
                segment_id: segments.next().flatten(),
            })
            .collect()
    }

    fn data(&self) -> RunData {
        let (mut states, mut issues) = (Vec::new(), Vec::new());
        let closed: Vec<&str> = (self.outcomes.iter())
            .filter(|outcome| outcome.kind != crate::model::OutcomeKind::Open)
            .map(|outcome| outcome.id.as_str())
            .collect();
        let mut add = |moment: &Moment, stage, round| {
            moment.collect(stage, round, &closed, &mut states, &mut issues);
        };
        add(&self.first, Stage::Baseline, 0);
        if let Some(again) = &self.again {
            add(again, Stage::Stability, 0);
        }
        for (round, moment) in (1..).zip(&self.rounds) {
            add(moment, Stage::Round, round);
        }
        if let Some(last) = &self.last {
            add(last, Stage::Final, self.planned_rounds);
        }
        RunData {
            config: self.config(),
            usage: Usage {
                steps: self.steps,
                failed_calls: self.failed_steps,
                ..Usage::default()
            },
            agents: self.agents(),
            states,
            posts: (self.posts.iter().enumerate())
                .map(|(at, written)| Post {
                    id: post(at),
                    seq: at as u32 + 1,
                    round: written.round,
                    agent_id: person(written.by),
                    kind: match written.to {
                        Some(_) => PostKind::Reply,
                        None => PostKind::Post,
                    },
                    parent_id: written.to.map(post),
                    content: written.text.clone(),
                    theme_id: written.theme.map(theme),
                })
                .collect(),
            reactions: (self.reactions.iter())
                .map(|one| Reaction {
                    agent_id: person(one.by),
                    post_id: post(one.to),
                    round: one.round,
                    kind: one.kind,
                })
                .collect(),
            themes: (self.themes.iter().enumerate())
                .map(|(at, title)| Theme {
                    id: theme(at),
                    title: title.clone(),
                    summary: String::new(),
                })
                .collect(),
            open_answers: (self.open.iter())
                .map(|told| OpenAnswer {
                    outcome_id: told.outcome.clone(),
                    agent_id: person(told.by),
                    text: told.text.clone(),
                    group: told.group.clone(),
                })
                .collect(),
            unsorted_posts: (self.posts.iter().enumerate())
                .filter(|(_, written)| written.unsorted)
                .map(|(at, _)| post(at))
                .collect(),
            unsorted_answers: (self.open.iter())
                .filter(|told| told.unsorted)
                .map(|told| (told.outcome.clone(), person(told.by)))
                .collect(),
            issues,
            report: self.report.then(written),
            ..RunData::default()
        }
    }
}

impl Moment {
    fn lengths(&self) -> impl Iterator<Item = (&str, usize)> {
        let lists = [
            ("moods", self.moods.as_ref().map(Vec::len)),
            ("emotions", self.emotions.as_ref().map(Vec::len)),
            ("confidence", self.confidence.as_ref().map(Vec::len)),
            ("actions", self.actions.as_ref().map(Vec::len)),
        ];
        let answers = self
            .answers
            .iter()
            .map(|(id, all)| (id.as_str(), all.len()));
        (lists.into_iter())
            .filter_map(|(name, length)| Some((name, length?)))
            .chain(answers)
    }

    fn collect(
        &self,
        stage: Stage,
        round: u32,
        closed: &[&str],
        states: &mut Vec<AgentState>,
        issues: &mut Vec<Issue>,
    ) {
        for (at, given) in self.stances.iter().enumerate() {
            let stance = match given {
                Some(Given::Missing(NoReply::NoReply)) => {
                    issues.push(Issue {
                        phase: match stage {
                            Stage::Final => Phase::Final,
                            _ => Phase::Baseline,
                        },
                        round: None,
                        agent_id: Some(person(at)),
                        message: "No reply.".to_owned(),
                        remote_text: None,
                    });
                    continue;
                }
                Some(Given::Stance(stance)) => Some(*stance),
                None => None,
            };
            let sentiment = self.moods.as_ref().map_or(stance, |all| all[at]);
            let emotion = (self.emotions.as_ref()).map_or(Some(Emotion::Neutral), |all| all[at]);
            let confidence = self.confidence.as_ref().map_or(Some(0.6), |all| all[at]);
            let answers: BTreeMap<String, Answer> = (self.answers.iter())
                .filter_map(|(id, all)| Some((id.clone(), all[at].clone()?)))
                .collect();
            let action = self.actions.as_ref().map_or(Action::Pass, |all| all[at]);
            let mut unclear: Vec<String> = [
                ("stance", stance.is_none()),
                ("sentiment", sentiment.is_none()),
                ("emotion", emotion.is_none()),
                ("confidence", confidence.is_none()),
            ]
            .into_iter()
            .filter(|(_, missing)| *missing)
            .map(|(name, _)| name.to_owned())
            .collect();
            if stage == Stage::Round {
                // Those who were not online were not asked.
                if action == Action::Idle {
                    unclear.clear();
                }
            } else {
                let open = closed.iter().filter(|id| !answers.contains_key(**id));
                unclear.extend(open.map(|id| (*id).to_owned()));
            }
            states.push(AgentState {
                agent_id: person(at),
                stage,
                round,
                stance,
                sentiment,
                emotion,
                confidence,
                action,
                answers,
                reason: String::new(),
                kept_stance: false,
                unclear,
                copied_example: self.copied.contains(&at),
            });
        }
    }
}

/// Everything about one value on a line for each of its parts, so that a change is easy to see.
fn lines(text: &mut String, name: &str, value: &impl Serialize) -> serde_json::Result<()> {
    let name = serde_json::to_string(name)?;
    let _ = write!(text, "    {name}: {{");
    if let Value::Object(parts) = serde_json::to_value(value)? {
        for (at, (key, part)) in parts.iter().enumerate() {
            let comma = if at == 0 { "" } else { "," };
            let _ = write!(text, "{comma}\n      \"{key}\": {part}");
        }
    }
    text.push_str("\n    }");
    Ok(())
}

/// What the engine says about the runs in `cases`, as JSON. The example `engine_results`
/// writes it to `tests/results/engine-results.json`.
///
/// # Errors
///
/// When `cases` is not in the format that `docs/development.md` describes.
pub fn engine_results(cases: &str) -> Result<String, Box<dyn std::error::Error>> {
    let cases: Cases = serde_json::from_str(cases)?;
    let mut found: BTreeMap<&str, (Simulation, Results)> = BTreeMap::new();
    let mut text = "{\n  \"runs\": {".to_owned();
    for (at, case) in cases.runs.iter().enumerate() {
        let name = case.name.as_str();
        case.check()?;
        let results = metrics::compute(name, case.status, &case.data())
            .ok_or_else(|| format!("nobody replied in “{name}”"))?;
        text.push_str(if at == 0 { "\n" } else { ",\n" });
        lines(&mut text, name, &results)?;
        let simulation = Simulation {
            id: name.to_owned(),
            status: case.status,
            config: case.config(),
            ..nothing_in_it()
        };
        if found.insert(name, (simulation, results)).is_some() {
            return Err(format!("two runs are called “{name}”").into());
        }
    }
    text.push_str("\n  },\n  \"headlines\": {");
    for (at, case) in cases.runs.iter().enumerate() {
        let (_, results) = &found[case.name.as_str()];
        text.push_str(if at == 0 { "\n" } else { ",\n" });
        lines(&mut text, &case.name, &metrics::headline(results))?;
    }
    text.push_str("\n  },\n  \"comparisons\": {");
    for (at, (a, b)) in cases.comparisons.iter().enumerate() {
        let side = |name: &str| {
            let (simulation, results) = found
                .get(name)
                .ok_or_else(|| format!("no run is called “{name}”"))?;
            Ok::<_, String>((simulation, results))
        };
        text.push_str(if at == 0 { "\n" } else { ",\n" });
        let comparison = metrics::compare(side(a)?, side(b)?);
        lines(&mut text, &format!("{a} / {b}"), &comparison)?;
    }
    text.push_str("\n  }\n}\n");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn runs_with_one_setup_and_one_seed_are_compared_as_such() {
        let note = |seeds: [&str; 2]| {
            let run = |name: &str, seed: &str| {
                format!(
                    r#"{{"name": "{name}", "status": "completed", "plannedRounds": 1{seed},
                        "first": {{"stances": [1, -1]}}, "last": {{"stances": [1, 1]}}}}"#
                )
            };
            let (a, b) = (run("a", seeds[0]), run("b", seeds[1]));
            let cases = format!(r#"{{"runs": [{a}, {b}], "comparisons": [["a", "b"]]}}"#);
            let found: Value = serde_json::from_str(&engine_results(&cases).unwrap()).unwrap();
            found["comparisons"]["a / b"]["note"].to_string()
        };
        let [seven, eight] = [r#", "seed": 7"#, r#", "seed": 8"#];
        assert!(note([seven, seven]).contains("The setups and seeds are the same, "));
        for seeds in [[seven, eight], ["", ""]] {
            assert!(note(seeds).contains("The setups are the same, "));
        }
    }

    #[test]
    fn a_list_of_the_wrong_length_is_named() {
        let first = r#"{"stances": [1, 1], "moods": [1, 1], "answers": {"buy": ["Yes"]}}"#;
        let cases = format!(
            r#"{{"runs": [{{"name": "a", "status": "completed", "first": {first}}}], "comparisons": []}}"#
        );
        assert_eq!(
            engine_results(&cases).unwrap_err().to_string(),
            "“buy” in “a” has 1 entries for 2 people"
        );
    }

    /// Otherwise the interface could have a rule of its own that no run shows.
    #[test]
    fn the_runs_reach_every_label_and_every_warning() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/results");
        let cases = std::fs::read_to_string(format!("{folder}/engine-cases.json")).unwrap();
        let results: Value = serde_json::from_str(&engine_results(&cases).unwrap()).unwrap();
        let runs = results["runs"].as_object().unwrap();
        let all = |part: &str, name: &str| -> BTreeSet<String> {
            let values = runs.values().map(|run| &run[part]);
            let values = values.flat_map(|value| match value {
                Value::Array(all) => all.iter().collect(),
                one => vec![one],
            });
            (values.filter_map(|value| value[name].as_str()))
                .map(str::to_owned)
                .collect()
        };
        let has = |found: BTreeSet<String>, wanted: &[&str]| {
            for one in wanted {
                assert!(found.contains(*one), "{one} is not in {found:?}");
            }
        };
        has(
            all("consensus", "label"),
            &[
                "Strong agreement",
                "Broad agreement",
                "Mixed views",
                "Divided",
                "No clear answers",
            ],
        );
        has(
            all("polarization", "label"),
            &["Low", "Some", "High", "Two camps", "No clear answers"],
        );
        has(
            all("sentiment", "label"),
            &[
                "Very negative",
                "Negative",
                "Mixed",
                "Positive",
                "Very positive",
            ],
        );
        let kinds: BTreeSet<&str> = (runs.values())
            .flat_map(|run| run["reliability"]["warnings"].as_array().unwrap())
            .map(|warning| warning["kind"].as_str().unwrap())
            .collect();
        // As the interface knows them, so that a new kind is missed here.
        let all = <metrics::WarningKind as ts_rs::TS>::inline(&ts_rs::Config::default());
        let all: BTreeSet<&str> = all
            .split(" | ")
            .map(|kind| kind.trim_matches('"'))
            .collect();
        assert_eq!(kinds, all);
    }
}
