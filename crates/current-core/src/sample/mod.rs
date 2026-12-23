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
        SimulationStatus, Stage, Theme,
    },
    report::{Finding, Report},
    storage::{ImportMeta, NewSpace, RunData, Store},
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
    // Saves the work of building it. The import checks again.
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
    let present = store.import_sample(
        &NewSpace {
            id: &space_id,
            name: SPACE,
            description: "A finished example to look around in. Delete it whenever you like.",
        },
        &simulation_id,
        NAME,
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
    )?;
    if let Some(sample) = present {
        return Ok(SampleLoaded {
            space_id: sample.space_id,
            simulation_id: sample.id,
            created: false,
        });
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
                prompt: "How much do you trust the co-op’s board?".to_owned(),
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
        "The sample refers to “{key}” and there is no such thing in it."
    ))
}

/// Turns the script into the records a real run would have stored.
fn build(script: Script) -> Result<RunData, ApiError> {
    let mut builder = Builder::new(script.themes);
    for person in &script.people {
        builder.person(person)?;
    }
    for (index, turns) in script.rounds.iter().enumerate() {
        builder.round(index as u32 + 1, turns)?;
    }
    builder.finish(script.report)
}

/// The records so far, and what the script calls them.
struct Builder {
    data: RunData,
    /// Themes by script key.
    themes: HashMap<String, Theme>,
    /// Current views by script key of the person.
    current: BTreeMap<String, AgentState>,
    /// Places in the list of posts by script key, such as `margit0`.
    posts: HashMap<String, usize>,
}

impl Builder {
    fn new(themes: Vec<ScriptTheme>) -> Self {
        let record = |theme: ScriptTheme| {
            let record = Theme {
                id: new_id(),
                title: theme.title,
                summary: theme.summary,
            };
            (theme.id, record)
        };
        Self {
            data: RunData {
                config: config(),
                ..RunData::default()
            },
            themes: themes.into_iter().map(record).collect(),
            current: BTreeMap::new(),
            posts: HashMap::new(),
        }
    }

    fn theme(&self, key: &str) -> Result<String, ApiError> {
        let theme = self.themes.get(key).ok_or_else(|| unknown(key))?;
        Ok(theme.id.clone())
    }

    fn post(&self, key: &str) -> Result<&Post, ApiError> {
        let at = self.posts.get(key).copied();
        at.and_then(|at| self.data.posts.get(at))
            .ok_or_else(|| unknown(key))
    }

    /// Adds a post and returns its place in the list.
    fn publish(
        &mut self,
        round: u32,
        agent_id: String,
        parent_id: Option<String>,
        content: &str,
        theme: &str,
    ) -> Result<usize, ApiError> {
        let theme_id = Some(self.theme(theme)?);
        let at = self.data.posts.len();
        self.data.posts.push(Post {
            id: new_id(),
            seq: at as u32 + 1,
            round,
            agent_id,
            kind: if parent_id.is_some() {
                PostKind::Reply
            } else {
                PostKind::Post
            },
            parent_id,
            content: content.to_owned(),
            theme_id,
        });
        Ok(at)
    }

    /// Adds a person with everything they said in private, and their first post.
    fn person(&mut self, person: &Person) -> Result<(), ApiError> {
        let id = new_id();
        let first = AgentState {
            action: Action::Post,
            reason: person.first.text.clone(),
            ..view(&id, Stage::Baseline, 0, &person.start)
        };
        let again = AgentState {
            stage: Stage::Stability,
            stance: Some(person.again),
            action: Action::Pass,
            ..first.clone()
        };
        let last = view(&id, Stage::Final, self.data.config.rounds, &person.last);
        self.data.states.extend([again, last, first.clone()]);
        self.current.insert(person.key.clone(), first);
        let post = self.publish(0, id.clone(), None, &person.first.text, &person.first.theme)?;
        self.posts.insert(format!("{}0", person.key), post);
        self.data.open_answers.push(OpenAnswer {
            outcome_id: "promise".to_owned(),
            agent_id: id.clone(),
            text: person.open.text.clone(),
            group: person.open.group.clone(),
        });
        self.data.agents.push(Agent {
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
        Ok(())
    }

    /// Plays one round and keeps everyone's view at its end.
    fn round(&mut self, round: u32, turns: &[Turn]) -> Result<(), ApiError> {
        for state in self.current.values_mut() {
            state.stage = Stage::Round;
            state.round = round;
            state.action = Action::Idle;
            state.answers.clear();
        }
        let mut written = Vec::new();
        for turn in turns {
            if let Some(post) = self.turn(round, turn)? {
                written.push((format!("{}{round}", turn.agent), post));
            }
        }
        // Everyone acts on the same snapshot, so new posts can be answered next round.
        self.posts.extend(written);
        self.data.states.extend(self.current.values().cloned());
        Ok(())
    }

    /// Changes one person's view and does what they do. Returns the place of a new post.
    fn turn(&mut self, round: u32, turn: &Turn) -> Result<Option<usize>, ApiError> {
        let state = (self.current.get_mut(&turn.agent)).ok_or_else(|| unknown(&turn.agent))?;
        state.action = turn.action;
        state.stance = turn.stance.or(state.stance);
        state.sentiment = turn.sentiment.or(state.sentiment);
        state.emotion = turn.emotion.or(state.emotion);
        if let Some(reason) = &turn.reason {
            state.reason.clone_from(reason);
        }
        let agent_id = state.agent_id.clone();
        let target = match &turn.target {
            Some(key) => Some(self.post(key)?.id.clone()),
            None => None,
        };
        let reaction = match turn.action {
            Action::Agree => Some(ReactionKind::Agree),
            Action::Disagree => Some(ReactionKind::Disagree),
            _ => None,
        };
        if let (Some(kind), Some(post_id)) = (reaction, &target) {
            self.data.reactions.push(Reaction {
                agent_id,
                post_id: post_id.clone(),
                round,
                kind,
            });
            return Ok(None);
        }
        let Some(text) = &turn.text else {
            return Ok(None);
        };
        let theme = turn.theme.as_deref().unwrap_or_default();
        self.publish(round, agent_id, target, text, theme).map(Some)
    }

    fn quote(&self, key: &str) -> Result<Quote, ApiError> {
        let post = self.post(key)?;
        let author = (self.data.agents.iter()).find(|agent| agent.id == post.agent_id);
        let state = self.data.states.iter().find(|state| {
            state.agent_id == post.agent_id
                && state.round == post.round
                && matches!(state.stage, Stage::Baseline | Stage::Round)
        });
        Ok(Quote {
            agent_id: post.agent_id.clone(),
            agent_name: author.map(|agent| agent.name.clone()).unwrap_or_default(),
            text: post.content.clone(),
            post_id: Some(post.id.clone()),
            round: Some(post.round),
            stance: state.and_then(|state| state.stance),
        })
    }

    fn report(&self, script: ScriptReport) -> Result<Report, ApiError> {
        let finding = |finding: ScriptFinding| -> Result<Finding, ApiError> {
            let evidence = finding.evidence.iter().map(|key| self.quote(key));
            Ok(Finding {
                evidence: evidence.collect::<Result<_, _>>()?,
                title: finding.title,
                detail: finding.detail,
            })
        };
        Ok(Report {
            headline: script.headline,
            summary: script.summary,
            findings: (script.findings.into_iter())
                .map(finding)
                .collect::<Result<_, _>>()?,
            risks: script.risks,
            recommendations: script.recommendations,
            confidence_note: script.confidence,
            left_out: 0,
        })
    }

    fn finish(mut self, report: ScriptReport) -> Result<RunData, ApiError> {
        (self.data.states).sort_by_key(|state| (state.stage, state.round));
        self.data.report = Some(self.report(report)?);
        self.data.follows = follow_network(&self.data.agents, u64::from(SEED));
        self.data.themes = self.themes.into_values().collect();
        Ok(self.data)
    }
}

/// What someone answers in a private poll.
fn view(agent_id: &str, stage: Stage, round: u32, view: &PrivateView) -> AgentState {
    AgentState {
        agent_id: agent_id.to_owned(),
        stage,
        round,
        stance: Some(view.stance),
        sentiment: Some(view.sentiment),
        emotion: Some(view.emotion),
        confidence: Some(view.confidence),
        action: Action::Pass,
        answers: BTreeMap::from([
            ("shopping".to_owned(), Answer::Choice(view.choice.clone())),
            ("trust".to_owned(), Answer::Scale(view.trust)),
        ]),
        reason: view.reason.clone(),
        kept_stance: false,
        unclear: Vec::new(),
        copied_example: false,
    }
}

#[cfg(test)]
mod tests;
