//! Domain types shared by storage, the engine, metrics and the API.
//!
//! Every type here is part of the TypeScript contract (see `contract`), so names and
//! doc comments are written for readers on both sides.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{error::ErrorReason, metrics::Headline};

/// A project that holds simulations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    /// Record id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Optional notes. Empty when unset.
    pub description: String,
    /// How many simulations the space holds.
    pub simulation_count: u32,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub updated_at: String,
}

/// Which wire protocol an endpoint speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    /// Any endpoint with an OpenAI-compatible `/chat/completions` route.
    Openai,
    /// The Anthropic Messages API.
    Anthropic,
}

/// Where a provider's API key comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum KeySource {
    /// Saved in Current's private keys file.
    Stored,
    /// Read from the environment variable named by `apiKeyEnv`.
    Env,
    /// No key is available. Local servers usually need none.
    None,
}

/// What a warning about an endpoint is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProviderWarningReason {
    /// The key, the secret headers or the prompts go to another computer without encryption.
    Unencrypted,
    /// A part that is stored and shown as it is could be a key.
    LooksLikeKey,
}

/// Something to know about an endpoint that does not keep it from working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderWarning {
    /// For code to branch on.
    pub reason: ProviderWarningReason,
    /// For people.
    pub message: String,
}

/// Something still to do for an endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProviderStep {
    /// Test the connection.
    Test,
    /// Choose a default model.
    Model,
}

/// A configured model endpoint. Never carries a key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    /// Record id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Wire protocol.
    pub kind: ProviderKind,
    /// Base URL, without the route.
    pub base_url: String,
    /// Model used when a simulation does not name one.
    pub default_model: String,
    /// Models offered in pickers.
    pub models: Vec<String>,
    /// Extra request headers. Every value counts as a credential and reads as `[hidden]`,
    /// except those of a few harmless names such as `anthropic-version` or `x-title`.
    pub headers: BTreeMap<String, String>,
    /// Environment variable to read the key from, if any.
    pub api_key_env: Option<String>,
    /// Where the key comes from right now.
    pub key_source: KeySource,
    /// Something about these settings the user should know, such as what is sent
    /// without encryption. Null when there is nothing. It does not keep the endpoint from working.
    pub warning: Option<String>,
    /// The parts of `warning`, each with a word for code to branch on.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<ProviderWarning>>")]
    pub warnings: Vec<ProviderWarning>,
    /// What is still to do before it is sure to work. It can be saved without, and a run
    /// needs only a model, which the simulation can name as well. Empty when nothing is.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<ProviderStep>>")]
    pub missing: Vec<ProviderStep>,
    /// When a connection test last passed with this format, address, key and these headers. A
    /// run that got answers counts as one. Null when none did, when one of them changed since,
    /// or when the key was rejected later. RFC 3339 UTC.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub tested_at: Option<String>,
    /// Seconds to wait for one reply before trying again.
    pub timeout_secs: u32,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub updated_at: String,
}

/// Where a simulation is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum SimulationStatus {
    /// Set up but never started.
    Draft,
    /// Running now, in this process or another one.
    Running,
    /// Finished every step.
    Completed,
    /// Stopped by an error. Results cover what was collected.
    Failed,
    /// Stopped by the user. Results cover what was collected.
    Cancelled,
}

impl Provider {
    /// One with nothing filled in, to put a draft on top of.
    pub(crate) fn blank(id: String, kind: ProviderKind, at: String) -> Self {
        Self {
            id,
            name: String::new(),
            kind,
            base_url: String::new(),
            default_model: String::new(),
            models: Vec::new(),
            headers: BTreeMap::new(),
            api_key_env: None,
            key_source: KeySource::None,
            warning: None,
            warnings: Vec::new(),
            missing: Vec::new(),
            tested_at: None,
            timeout_secs: 120,
            created_at: at.clone(),
            updated_at: at,
        }
    }
}

impl SimulationStatus {
    /// The word for it in every answer and file.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "draft" => Self::Draft,
            "running" => Self::Running,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

/// A variable of the scenario, held true for every agent from the start.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Factor {
    /// Id, unique within the simulation. Filled in when missing.
    pub id: String,
    /// What varies, for example `Price`.
    pub name: String,
    /// Its value in this run, for example `$49 a month, up from $39`.
    pub value: String,
    /// Optional extra detail.
    pub note: Option<String>,
}

/// A group of agents that share a description.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Segment {
    /// Id, unique within the simulation. Filled in when missing.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Who these people are.
    pub description: String,
    /// Percentage of the population. Shares are scaled to add up to 100.
    pub share: f64,
}

/// Who takes part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Population {
    /// Number of agents, 4 to 200.
    pub size: u32,
    /// Groups. Empty means one general, varied population.
    pub segments: Vec<Segment>,
}

impl Default for Population {
    fn default() -> Self {
        Self {
            size: 24,
            segments: Vec::new(),
        }
    }
}

/// How an outcome is answered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum OutcomeKind {
    /// One of a fixed list of options.
    #[default]
    Choice,
    /// A number in a range.
    Scale,
    /// Short free text, asked once at the end.
    Open,
}

/// Something the simulation measures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Outcome {
    /// Id, unique within the simulation. Filled in when missing.
    pub id: String,
    /// How it is answered.
    pub kind: OutcomeKind,
    /// The question put to each agent.
    pub prompt: String,
    /// Options for a `choice`. Empty for other kinds.
    pub options: Vec<String>,
    /// Lowest value of a `scale`. Defaults to 0.
    pub scale_min: Option<f64>,
    /// Highest value of a `scale`. Defaults to 10.
    pub scale_max: Option<f64>,
    /// What the lowest value means.
    pub min_label: Option<String>,
    /// What the highest value means.
    pub max_label: Option<String>,
}

impl Outcome {
    /// The range of a `scale` outcome, with defaults applied.
    pub fn range(&self) -> (f64, f64) {
        (
            self.scale_min.unwrap_or(0.0),
            self.scale_max.unwrap_or(10.0),
        )
    }
}

/// News that reaches every agent at the start of a round.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Event {
    /// Id, unique within the simulation. Filled in when missing.
    pub id: String,
    /// Round it happens in, counted from 1.
    pub round: u32,
    /// What agents hear.
    pub content: String,
}

/// What the user defines before a run. Any field left out takes its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SimulationConfig {
    /// What the user wants to learn. Needed to run.
    pub question: String,
    /// Statement to measure stance against. Empty means the model writes one from the
    /// question. Duplicates carry the original's, so the two runs can be compared. Refer
    /// to factors in words ("the proposed fee"), not by value, so it fits every variation.
    pub proposition: String,
    /// Background such as an announcement, policy or notes. May be empty.
    pub context: String,
    /// Variables of the scenario.
    pub factors: Vec<Factor>,
    /// Who takes part.
    pub population: Population,
    /// What to measure.
    pub outcomes: Vec<Outcome>,
    /// Timed news.
    pub events: Vec<Event>,
    /// Discussion rounds, 0 to 20. With 0, agents answer once and never talk.
    pub rounds: u32,
    /// Provider to run on. Needed to run.
    pub provider_id: Option<String>,
    /// Model to run. Empty means the provider's default.
    pub model: String,
    /// Sampling temperature, 0 to 2. Endpoints that do not accept one ignore it.
    pub temperature: f64,
    /// Requests in flight at once, 1 to 32.
    pub concurrency: u32,
    /// Share of agents who take part in each round, 0.1 to 1. Everyone does when there is news.
    pub active_share: f64,
    /// Ask the first question twice, to measure how much answers vary on their own.
    pub stability_check: bool,
    /// Makes the people, the follow network and scheduling repeatable. Picked at run time
    /// when null.
    pub seed: Option<u32>,
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self {
            question: String::new(),
            proposition: String::new(),
            context: String::new(),
            factors: Vec::new(),
            population: Population::default(),
            outcomes: Vec::new(),
            events: Vec::new(),
            rounds: 6,
            provider_id: None,
            model: String::new(),
            temperature: 0.8,
            concurrency: 4,
            active_share: 0.6,
            stability_check: true,
            seed: None,
        }
    }
}

/// Step of a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Not started.
    #[default]
    Idle,
    /// Turning the question into a neutral brief and a proposition.
    Preparing,
    /// Creating the people.
    Population,
    /// Every agent answers alone.
    Baseline,
    /// The same questions again, before any discussion.
    Stability,
    /// Agents react to each other.
    Rounds,
    /// Every agent answers alone once more.
    Final,
    /// Finding themes in the posts.
    Themes,
    /// Writing the report.
    Report,
    /// Nothing left to do.
    Done,
}

/// How far a run has come.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    /// Current step.
    pub phase: Phase,
    /// Rounds fully finished. 0 while the first answers are collected.
    pub round: u32,
    /// Rounds the run will have.
    pub total_rounds: u32,
    /// Work items finished in the current step.
    pub step_done: u32,
    /// Work items in the current step.
    pub step_total: u32,
    /// Overall progress, 0 to 1. Never goes backwards.
    pub fraction: f64,
    /// One line for people, for example `Round 3 of 6`.
    pub message: String,
}

/// What a run cost.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Usage {
    /// Tokens sent, as counted by the endpoint. 0 when it does not report usage.
    pub prompt_tokens: u64,
    /// Tokens received, as counted by the endpoint.
    pub completion_tokens: u64,
    /// Requests sent to the endpoint, whatever became of them. A step takes one, a second
    /// one when something in the reply was unclear, and one more for each retry. Runs
    /// from before retries were counted have only the requests that got a reply.
    pub calls: u32,
    /// Steps that were tried: one answer of one person, one batch of new people and so on.
    /// 0 for runs from before this was counted.
    pub steps: u32,
    /// Steps that failed after every retry.
    pub failed_calls: u32,
    /// Wall-clock time.
    pub duration_ms: u64,
}

/// A simulation with its full setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Simulation {
    /// Record id.
    pub id: String,
    /// Space it belongs to.
    pub space_id: String,
    /// Display name.
    pub name: String,
    /// Goes up with every change to the name, the setup or the space, and
    /// with every start. Send it back as `expectedRevision` to make sure that nothing changed in between.
    pub revision: u32,
    /// Where it is in its life.
    pub status: SimulationStatus,
    /// What the user defined.
    pub config: SimulationConfig,
    /// How far the run has come.
    pub progress: Progress,
    /// Whether the run is over although the database does not have its end yet: it still counts
    /// as `running`, and `error` says what keeps it from being saved. Current keeps trying.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub end_unsaved: bool,
    /// Why it failed, or with `endUnsaved` why its end could not be saved yet. Null
    /// otherwise.
    pub error: Option<String>,
    /// What exactly went wrong, for code to branch on. Null when nothing depends on it.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub error_reason: Option<ErrorReason>,
    /// What the endpoint said about it, in its own words. Null when it said nothing.
    pub remote_text: Option<String>,
    /// What the run cost so far.
    pub usage: Usage,
    /// Key numbers of a run that is over. Null before that, and when it ended without
    /// answers.
    pub headline: Option<Headline>,
    /// The statement stance is measured against. Empty until the run has prepared it.
    pub proposition: String,
    /// The neutral summary every agent reads. Empty until the run has prepared it.
    pub brief: String,
    /// Name of the provider at the time of the run.
    pub provider_name: Option<String>,
    /// Model the run used.
    pub model: Option<String>,
    /// The simulation this one was copied from. Null when it is no copy, or the original is
    /// deleted.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub copied_from: Option<CopiedFrom>,
    /// Whether this is the bundled example.
    pub sample: bool,
    /// Key the caller chose when creating it, unique among all simulations. Null without.
    pub external_key: Option<String>,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub updated_at: String,
    /// RFC 3339 UTC.
    pub started_at: Option<String>,
    /// RFC 3339 UTC.
    pub finished_at: Option<String>,
}

/// The original of a copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CopiedFrom {
    /// Id of the simulation.
    pub id: String,
    /// Its name now.
    pub name: String,
}

/// Stance bands. Support is above +0.2, oppose is below -0.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    /// Stance above +0.2.
    Support,
    /// Stance from -0.2 to +0.2.
    Neutral,
    /// Stance below -0.2.
    Oppose,
}

impl Band {
    /// The band a stance falls in.
    pub fn of(stance: f64) -> Self {
        if stance > 0.2 {
            Self::Support
        } else if stance < -0.2 {
            Self::Oppose
        } else {
            Self::Neutral
        }
    }

    /// Lowercase word for reports.
    pub fn label(self) -> &'static str {
        match self {
            Self::Support => "support",
            Self::Neutral => "neutral",
            Self::Oppose => "oppose",
        }
    }
}

/// The fixed set of emotions an agent can report.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs, reason = "the names say it")]
pub enum Emotion {
    Enthusiastic,
    Hopeful,
    Curious,
    #[default]
    Neutral,
    Skeptical,
    Anxious,
    Frustrated,
    Angry,
}

impl Emotion {
    /// Every emotion, from most positive to most negative.
    pub const ALL: [Self; 8] = [
        Self::Enthusiastic,
        Self::Hopeful,
        Self::Curious,
        Self::Neutral,
        Self::Skeptical,
        Self::Anxious,
        Self::Frustrated,
        Self::Angry,
    ];

    /// Lowercase name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enthusiastic => "enthusiastic",
            Self::Hopeful => "hopeful",
            Self::Curious => "curious",
            Self::Neutral => "neutral",
            Self::Skeptical => "skeptical",
            Self::Anxious => "anxious",
            Self::Frustrated => "frustrated",
            Self::Angry => "angry",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.as_str() == text)
    }
}

/// An answer to a `choice` outcome (the option's text) or a `scale` outcome (a number).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum Answer {
    /// Value on a scale.
    Scale(f64),
    /// Text of the chosen option.
    Choice(String),
}

/// When a view was recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// First private answer, before any discussion.
    Baseline,
    /// The same question again, still before any discussion.
    Stability,
    /// During a discussion round.
    Round,
    /// Private answer after the last round.
    Final,
}

impl Stage {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Stability => "stability",
            Self::Round => "round",
            Self::Final => "final",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "baseline" => Self::Baseline,
            "stability" => Self::Stability,
            "round" => Self::Round,
            "final" => Self::Final,
            _ => return None,
        })
    }
}

/// What an agent did in a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// Wrote a new post.
    Post,
    /// Replied to someone.
    Reply,
    /// Agreed with a post.
    Agree,
    /// Disagreed with a post.
    Disagree,
    /// Read the feed and did nothing.
    Pass,
    /// Was not online this round, so the earlier view stands.
    Idle,
    /// The model call failed, so the earlier view stands.
    Failed,
}

impl Action {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Post => "post",
            Self::Reply => "reply",
            Self::Agree => "agree",
            Self::Disagree => "disagree",
            Self::Pass => "pass",
            Self::Idle => "idle",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "post" => Self::Post,
            "reply" => Self::Reply,
            "agree" => Self::Agree,
            "disagree" => Self::Disagree,
            "pass" => Self::Pass,
            "idle" => Self::Idle,
            "failed" => Self::Failed,
            _ => return None,
        })
    }

    /// Whether the agent wrote something or reacted to something.
    pub fn is_participation(self) -> bool {
        matches!(
            self,
            Self::Post | Self::Reply | Self::Agree | Self::Disagree
        )
    }
}

/// A simulated person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    /// Record id.
    pub id: String,
    /// Full name, unique within the simulation.
    pub name: String,
    /// Age in years.
    pub age: u32,
    /// What they do.
    pub occupation: String,
    /// Where they live.
    pub location: String,
    /// Short character notes: how affected they are, how they take change, how they talk.
    pub traits: Vec<String>,
    /// Two or three sentences about them.
    pub bio: String,
    /// How much others notice them, 0 to 1.
    pub influence: f64,
    /// How talkative they are, 0 to 1.
    pub activity: f64,
    /// Segment they belong to. Null for a general population.
    pub segment_id: Option<String>,
}

/// An agent's view at one point of the run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentState {
    /// Whose view this is.
    pub agent_id: String,
    /// When it was recorded.
    pub stage: Stage,
    /// 0 before the discussion. The final answer carries the number of the last round.
    pub round: u32,
    /// View of the proposition, -1 (against) to 1 (for). Null when they never took a clear
    /// position.
    pub stance: Option<f64>,
    /// Mood, -1 (negative) to 1 (positive). Null when no answer could be read.
    pub sentiment: Option<f64>,
    /// Main emotion. Null when no answer could be read.
    pub emotion: Option<Emotion>,
    /// How sure they are, 0 to 1. Null when no answer could be read.
    pub confidence: Option<f64>,
    /// What they did this round.
    pub action: Action,
    /// Answers to `choice` and `scale` outcomes, keyed by outcome id. Asked in private
    /// answers only, so empty during rounds.
    pub answers: BTreeMap<String, Answer>,
    /// In their words, why their view is what it is. Empty when they did not say.
    pub reason: String,
    /// The agent named a new stance without giving a reason, so the old one was kept.
    pub kept_stance: bool,
    /// Parts of this answer that were missing or unclear after asking twice: `stance`,
    /// `sentiment`, `emotion`, `confidence` or an outcome id. During rounds the earlier
    /// value stands in for them.
    #[serde(default)]
    pub unclear: Vec<String>,
    /// The answer repeats the format example from the prompt instead of giving a view.
    #[serde(default)]
    pub copied_example: bool,
}

/// Original post or reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PostKind {
    /// Starts a conversation.
    Post,
    /// Answers another post.
    Reply,
}

/// Something an agent wrote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Post {
    /// Record id.
    pub id: String,
    /// Order within the simulation, counted from 1.
    pub seq: u32,
    /// Round it was written in.
    pub round: u32,
    /// Author.
    pub agent_id: String,
    /// Post or reply.
    pub kind: PostKind,
    /// The post a reply answers.
    pub parent_id: Option<String>,
    /// Text.
    pub content: String,
    /// Theme it was sorted into, if any.
    pub theme_id: Option<String>,
}

/// Agreement or disagreement with a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs, reason = "the names say it")]
pub enum ReactionKind {
    Agree,
    Disagree,
}

/// One agent's reaction to one post.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Reaction {
    /// Who reacted.
    pub agent_id: String,
    /// To which post.
    pub post_id: String,
    /// In which round.
    pub round: u32,
    /// How.
    pub kind: ReactionKind,
}

/// One follow link. The follower sees the followee's posts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Follow {
    /// Who follows.
    pub follower_id: String,
    /// Who is followed.
    pub followee_id: String,
}

/// A topic found in the posts by the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    /// Record id.
    pub id: String,
    /// Short title.
    pub title: String,
    /// One sentence on what people said.
    pub summary: String,
}

/// An agent's answer to an `open` outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenAnswer {
    /// Which outcome.
    pub outcome_id: String,
    /// Who answered.
    pub agent_id: String,
    /// What they said.
    pub text: String,
    /// Group the answer was sorted into, if grouping worked.
    pub group: Option<String>,
}

/// A step that failed after retries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// Step it happened in.
    pub phase: Phase,
    /// Round, when it happened during the discussion.
    pub round: Option<u32>,
    /// Agent it concerns, if any.
    pub agent_id: Option<String>,
    /// What went wrong.
    pub message: String,
    /// What the endpoint said about it, in its own words, up to 300 characters. Null when
    /// it said nothing.
    pub remote_text: Option<String>,
}

/// A finished simulation with nothing in it.
#[cfg(any(test, feature = "contract"))]
pub(crate) fn nothing_in_it() -> Simulation {
    Simulation {
        id: "s".into(),
        space_id: "sp".into(),
        name: String::new(),
        revision: 1,
        status: SimulationStatus::Completed,
        config: SimulationConfig::default(),
        progress: Progress::default(),
        end_unsaved: false,
        error: None,
        error_reason: None,
        remote_text: None,
        usage: Usage::default(),
        headline: None,
        proposition: String::new(),
        brief: String::new(),
        provider_name: None,
        model: None,
        copied_from: None,
        sample: false,
        external_key: None,
        created_at: String::new(),
        updated_at: String::new(),
        started_at: None,
        finished_at: None,
    }
}
