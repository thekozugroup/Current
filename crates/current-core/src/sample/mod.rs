//! The bundled example: a grocery co-op thinking about self-checkout.
//!
//! People, posts and answers are written by hand in `co-op.json`. Every number is
//! computed by the same code as for a real run.

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use crate::{
    api::types::SampleLoaded,
    engine::follow_network,
    error::ApiError,
    metrics::{self, Quote},
    model::{
        Action, Agent, AgentState, Answer, Emotion, Event, Factor, OpenAnswer, Outcome,
        OutcomeKind, Population, Post, PostKind, Reaction, ReactionKind, Segment, SimulationConfig,
        SimulationStatus, Stage, Theme, Usage,
    },
    report::{Finding, Report},
    storage::{ImportMeta, RunData, Store},
    util::{new_id, now},
};

const SPACE: &str = "Sample space";
const NAME: &str = "Self-checkout in the co-op";
const PROPOSITION: &str = "The co-op should replace most staffed checkouts with self-checkout.";
const SEED: u32 = 1200;

/// `co-op.json`.
#[derive(Deserialize)]
struct Script {
    themes: Vec<ScriptTheme>,
    people: Vec<Person>,
    rounds: Vec<Vec<Turn>>,
    report: ScriptReport,
}

#[derive(Deserialize)]
struct ScriptTheme {
    id: String,
    title: String,
    summary: String,
}

#[derive(Deserialize)]
struct Person {
    key: String,
    name: String,
    age: u32,
    occupation: String,
    location: String,
    segment: String,
    traits: Vec<String>,
    bio: String,
    influence: f64,
    activity: f64,
    start: PrivateView,
    /// Stance when the first question was asked again.
    again: f64,
    first: Line,
    #[serde(rename = "final")]
    last: PrivateView,
    open: OpenLine,
}

#[derive(Deserialize)]
struct PrivateView {
    stance: f64,
    sentiment: f64,
    emotion: Emotion,
    confidence: f64,
    choice: String,
    trust: f64,
    #[serde(default)]
    reason: String,
}

#[derive(Deserialize)]
struct Line {
    text: String,
    theme: String,
}

#[derive(Deserialize)]
struct OpenLine {
    group: Option<String>,
    text: String,
}

#[derive(Deserialize)]
struct Turn {
    agent: String,
    action: Action,
    /// Author's key and round of the post, such as `margit0`.
    target: Option<String>,
    text: Option<String>,
    theme: Option<String>,
    stance: Option<f64>,
    sentiment: Option<f64>,
    emotion: Option<Emotion>,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct ScriptReport {
    headline: String,
    summary: String,
    findings: Vec<ScriptFinding>,
    risks: Vec<String>,
    recommendations: Vec<String>,
    confidence: String,
}

#[derive(Deserialize)]
struct ScriptFinding {
    title: String,
    detail: String,
    evidence: Vec<String>,
}

/// Adds the sample, or finds it when it is already there.
pub(crate) fn load(store: &Store) -> Result<SampleLoaded, ApiError> {
    if let Some(sample) = store.sample()? {
        return Ok(SampleLoaded {
            space_id: sample.space_id,
            simulation_id: sample.id,
            created: false,
        });
    }
    let data = build(serde_json::from_str(include_str!("co-op.json"))?)?;
    let (space_id, simulation_id) = (new_id(), new_id());
    let results = metrics::compute(&simulation_id, SimulationStatus::Completed, &data)
        .ok_or_else(|| ApiError::internal("The sample has no answers."))?;
    let at = now();
    store.insert_space(
        &space_id,
        SPACE,
        "A finished example to look around in. Delete it whenever you like.",
    )?;
    let filled = store
        .insert_simulation(&simulation_id, &space_id, NAME, &data.config)
        .and_then(|()| {
            store.import_run(
                &simulation_id,
                &data,
                &ImportMeta {
                    headline: &metrics::headline(&results),
                    proposition: PROPOSITION,
                    brief: BRIEF,
                    provider_name: "Bundled example",
                    model: "Written by hand",
                    started_at: &at,
                    finished_at: &at,
                },
            )
        });
    if let Err(error) = filled {
        // Do not leave a half-filled space behind. The first error is the useful one.
        let _ = store.delete_space(&space_id);
        return Err(error);
    }
    Ok(SampleLoaded {
        space_id,
        simulation_id,
        created: true,
    })
}

const BRIEF: &str = "Tarn Valley Co-op runs 12 grocery stores owned by its members. The board is considering replacing most staffed checkouts with self-checkout. Each store would keep 2 staffed lanes instead of 6 and open two hours longer, from 7:00 to 23:00. The board has not said what would happen to the checkout staff.";

fn config() -> SimulationConfig {
    let factor = |id: &str, name: &str, value: &str, note: &str| Factor {
        id: id.to_owned(),
        name: name.to_owned(),
        value: value.to_owned(),
        note: Some(note.to_owned()),
    };
    let segment = |id: &str, name: &str, description: &str, share: f64| Segment {
        id: id.to_owned(),
        name: name.to_owned(),
        description: description.to_owned(),
        share,
    };
    SimulationConfig {
        question: "How would members react if we replaced most staffed checkouts with self-checkout?".to_owned(),
        proposition: PROPOSITION.to_owned(),
        context: "Tarn Valley Co-op runs 12 grocery stores in small towns. Members own it and elect the board. Most stores have 6 staffed checkouts, and evening shifts are hard to fill. The plan would add self-checkout machines, keep a few staffed lanes and use the freed hours to open longer. The checkout staff heard about the plan at the same time as the members.".to_owned(),
        factors: vec![
            factor("lanes", "Staffed lanes kept", "2 per store, down from 6", "The number most people will notice"),
            factor("hours", "Opening hours", "7:00 to 23:00, two hours longer than now", "Only possible with fewer staffed lanes"),
            factor("staff", "What happens to checkout staff", "Not announced yet", "The board answers this in round 3"),
        ],
        population: Population {
            size: 28,
            segments: vec![
                segment("older", "Long-time older members", "Members for decades, mostly retired. Shop often, in the daytime, and know the staff.", 30.0),
                segment("parents", "Busy parents", "Shop in a hurry around work and school, with full trolleys at the weekend.", 30.0),
                segment("young", "Students and young workers", "Small baskets, late hours and little money.", 20.0),
                segment("staff", "Staff and their families", "Work in the stores or live with someone who does.", 20.0),
            ],
        },
        outcomes: vec![
            Outcome {
                id: "shopping".to_owned(),
                kind: OutcomeKind::Choice,
                prompt: "If this happens, what will you do?".to_owned(),
                options: ["Keep shopping there", "Shop there less", "Switch stores"].map(str::to_owned).to_vec(),
                ..Outcome::default()
            },
            Outcome {
                id: "trust".to_owned(),
                kind: OutcomeKind::Scale,
                prompt: "How much do you trust the co-op's board?".to_owned(),
                scale_min: Some(0.0),
                scale_max: Some(10.0),
                min_label: Some("Not at all".to_owned()),
                max_label: Some("Completely".to_owned()),
                ..Outcome::default()
            },
            Outcome {
                id: "promise".to_owned(),
                kind: OutcomeKind::Open,
                prompt: "What would the board have to promise for you to accept this?".to_owned(),
                ..Outcome::default()
            },
        ],
        events: vec![Event {
            id: "no-layoffs".to_owned(),
            round: 3,
            content: "The board promises that no checkout worker will be laid off. Staff whose lane closes move to floor roles at the same pay, such as helping customers at the self-checkouts.".to_owned(),
        }],
        rounds: 6,
        seed: Some(SEED),
        ..SimulationConfig::default()
    }
}

fn unknown(key: &str) -> ApiError {
    ApiError::internal(format!(
        "The sample refers to \"{key}\", which does not exist."
    ))
}

/// Turns the script into the records a real run would have stored.
fn build(script: Script) -> Result<RunData, ApiError> {
    let config = config();
    let themes: HashMap<String, Theme> = script
        .themes
        .into_iter()
        .map(|theme| {
            let record = Theme {
                id: new_id(),
                title: theme.title,
                summary: theme.summary,
            };
            (theme.id, record)
        })
        .collect();
    let theme = |key: &str| -> Result<Option<String>, ApiError> {
        Ok(Some(
            themes.get(key).ok_or_else(|| unknown(key))?.id.clone(),
        ))
    };

    let mut agents = Vec::new();
    let mut states: Vec<AgentState> = Vec::new();
    let mut posts: Vec<Post> = Vec::new();
    let mut reactions = Vec::new();
    let mut open_answers = Vec::new();
    // Current view and post ids by script key.
    let mut current: BTreeMap<String, AgentState> = BTreeMap::new();
    let mut post_ids: HashMap<String, usize> = HashMap::new();

    for person in &script.people {
        let id = new_id();
        let view = |stage, round, view: &PrivateView, reason: &str| AgentState {
            agent_id: id.clone(),
            stage,
            round,
            stance: view.stance,
            sentiment: view.sentiment,
            emotion: view.emotion,
            confidence: view.confidence,
            action: if stage == Stage::Baseline {
                Action::Post
            } else {
                Action::Pass
            },
            answers: BTreeMap::from([
                ("shopping".to_owned(), Answer::Choice(view.choice.clone())),
                ("trust".to_owned(), Answer::Scale(view.trust)),
            ]),
            reason: reason.to_owned(),
            kept_stance: false,
        };
        let first = view(Stage::Baseline, 0, &person.start, &person.first.text);
        states.push(AgentState {
            stage: Stage::Stability,
            stance: person.again,
            action: Action::Pass,
            ..first.clone()
        });
        states.push(view(
            Stage::Final,
            config.rounds,
            &person.last,
            &person.last.reason,
        ));
        states.push(first.clone());
        current.insert(person.key.clone(), first);
        post_ids.insert(format!("{}0", person.key), posts.len());
        posts.push(Post {
            id: new_id(),
            seq: posts.len() as u32 + 1,
            round: 0,
            agent_id: id.clone(),
            kind: PostKind::Post,
            parent_id: None,
            content: person.first.text.clone(),
            theme_id: theme(&person.first.theme)?,
        });
        open_answers.push(OpenAnswer {
            outcome_id: "promise".to_owned(),
            agent_id: id.clone(),
            text: person.open.text.clone(),
            group: person.open.group.clone(),
        });
        agents.push(Agent {
            id,
            name: person.name.clone(),
            age: person.age,
            occupation: person.occupation.clone(),
            location: person.location.clone(),
            traits: person.traits.clone(),
            bio: person.bio.clone(),
            influence: person.influence,
            activity: person.activity,
            segment_id: Some(person.segment.clone()),
        });
    }

    for (index, turns) in script.rounds.iter().enumerate() {
        let round = index as u32 + 1;
        for state in current.values_mut() {
            state.stage = Stage::Round;
            state.round = round;
            state.action = Action::Idle;
            state.answers.clear();
        }
        let mut written = Vec::new();
        for turn in turns {
            let state = current
                .get_mut(&turn.agent)
                .ok_or_else(|| unknown(&turn.agent))?;
            state.action = turn.action;
            state.stance = turn.stance.unwrap_or(state.stance);
            state.sentiment = turn.sentiment.unwrap_or(state.sentiment);
            state.emotion = turn.emotion.unwrap_or(state.emotion);
            if let Some(reason) = &turn.reason {
                state.reason.clone_from(reason);
            }
            let agent_id = state.agent_id.clone();
            let target = match &turn.target {
                Some(key) => Some(
                    posts[*post_ids.get(key).ok_or_else(|| unknown(key))?]
                        .id
                        .clone(),
                ),
                None => None,
            };
            let reaction = match turn.action {
                Action::Agree => Some(ReactionKind::Agree),
                Action::Disagree => Some(ReactionKind::Disagree),
                _ => None,
            };
            if let (Some(kind), Some(post_id)) = (reaction, target.clone()) {
                reactions.push(Reaction {
                    agent_id,
                    post_id,
                    round,
                    kind,
                });
            } else if let Some(text) = &turn.text {
                written.push((format!("{}{round}", turn.agent), posts.len()));
                posts.push(Post {
                    id: new_id(),
                    seq: posts.len() as u32 + 1,
                    round,
                    agent_id,
                    kind: if target.is_some() {
                        PostKind::Reply
                    } else {
                        PostKind::Post
                    },
                    parent_id: target,
                    content: text.clone(),
                    theme_id: theme(turn.theme.as_deref().unwrap_or_default())?,
                });
            }
        }
        // Everyone acts on the same snapshot, so new posts can be answered next round.
        post_ids.extend(written);
        states.extend(current.values().cloned());
    }
    states.sort_by_key(|state| (state.stage, state.round));

    let quote = |key: &String| -> Result<Quote, ApiError> {
        let post = &posts[*post_ids.get(key).ok_or_else(|| unknown(key))?];
        Ok(Quote {
            agent_id: post.agent_id.clone(),
            agent_name: agents
                .iter()
                .find(|agent| agent.id == post.agent_id)
                .map(|agent| agent.name.clone())
                .unwrap_or_default(),
            text: post.content.clone(),
            post_id: Some(post.id.clone()),
            round: Some(post.round),
            stance: states
                .iter()
                .find(|state| {
                    state.agent_id == post.agent_id
                        && state.round == post.round
                        && matches!(state.stage, Stage::Baseline | Stage::Round)
                })
                .map_or(0.0, |state| state.stance),
        })
    };
    let report = Report {
        headline: script.report.headline,
        summary: script.report.summary,
        findings: script
            .report
            .findings
            .into_iter()
            .map(|finding| {
                Ok(Finding {
                    evidence: finding
                        .evidence
                        .iter()
                        .map(quote)
                        .collect::<Result<_, ApiError>>()?,
                    title: finding.title,
                    detail: finding.detail,
                })
            })
            .collect::<Result<_, ApiError>>()?,
        risks: script.report.risks,
        recommendations: script.report.recommendations,
        confidence_note: script.report.confidence,
    };
    Ok(RunData {
        follows: follow_network(&agents, u64::from(SEED)),
        config,
        usage: Usage::default(),
        agents,
        states,
        posts,
        reactions,
        themes: themes.into_values().collect(),
        open_answers,
        issues: Vec::new(),
        report: Some(report),
    })
}

#[cfg(test)]
mod tests;
