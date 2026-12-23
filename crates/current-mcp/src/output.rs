//! Structured results. Field names are snake case, as the arguments are.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::input::{Event, Factor, Outcome, Segment};

/// A record by id and name.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub(crate) struct Ref {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Space {
    pub id: String,
    pub name: String,
    pub description: String,
    pub simulations: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Spaces {
    pub spaces: Vec<Space>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Provider {
    pub id: String,
    pub name: String,
    /// `openai` or `anthropic`.
    pub kind: String,
    pub base_url: String,
    pub default_model: String,
    /// `stored` (saved in the app), `env` (read from a variable) or `none`.
    pub key_source: String,
    pub api_key_env: Option<String>,
    /// Names of the extra headers. Values are not returned.
    pub headers: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Providers {
    pub providers: Vec<Provider>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct AddedProvider {
    pub provider: Provider,
    /// Something to fix before the first run.
    pub warning: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SimulationRow {
    pub id: String,
    pub name: String,
    pub space: Ref,
    pub status: String,
    pub question: String,
    pub rounds: u32,
    pub population_size: u32,
    /// Share who support, 0 to 1. Null until there are answers.
    pub support: Option<f64>,
    pub created_at: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Simulations {
    /// Newest first.
    pub simulations: Vec<SimulationRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Created {
    pub id: String,
    pub name: String,
    pub space: Ref,
    /// True when the space did not exist and was created.
    pub space_created: bool,
    pub status: String,
    pub provider: Ref,
    /// Model the run will use.
    pub model: String,
    pub population_size: u32,
    pub rounds: u32,
    /// Model calls a run is expected to make.
    pub estimated_calls: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Duplicated {
    pub id: String,
    pub name: String,
    pub source_id: String,
    pub status: String,
    /// What differs from the source.
    pub changed: Vec<String>,
    pub estimated_calls: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SegmentSize {
    pub name: String,
    pub size: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Estimate {
    pub id: String,
    /// Model calls in total, before retries.
    pub calls: u32,
    /// Calls by step.
    pub breakdown: Map<String, Value>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub segments: Vec<SegmentSize>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub(crate) struct Progress {
    /// Step of the run, such as `baseline`, `rounds` or `done`.
    pub phase: String,
    pub round: u32,
    pub total_rounds: u32,
    pub percent: f64,
    pub message: String,
}

/// Status of a run, with its results once it has finished.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct RunResult {
    pub id: String,
    pub name: String,
    pub status: String,
    /// False while the run is still going.
    pub finished: bool,
    pub progress: Progress,
    /// Key results. Null while running or when there are no answers yet.
    pub summary: Option<Summary>,
    /// What to call next, when there is something left to do.
    pub next: Option<String>,
}

/// The setup, named as the arguments of `create_simulation` are.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Config {
    pub question: String,
    pub proposition: String,
    /// Long backgrounds are cut off here. The run uses the whole text.
    pub context: String,
    pub factors: Vec<Factor>,
    pub population_size: u32,
    pub segments: Vec<Segment>,
    pub outcomes: Vec<Outcome>,
    pub events: Vec<Event>,
    pub rounds: u32,
    pub temperature: f64,
    pub concurrency: u32,
    pub active_share: f64,
    pub stability_check: bool,
    pub seed: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Usage {
    pub calls: u32,
    pub failed_calls: u32,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SimulationDetail {
    pub id: String,
    pub name: String,
    pub space: Ref,
    pub status: String,
    pub finished: bool,
    pub progress: Progress,
    /// Why the run failed.
    pub error: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub config: Config,
    pub usage: Usage,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub(crate) struct Share {
    pub count: u32,
    pub total: u32,
    pub share: f64,
    /// Lower end of the 95% interval. It covers sample size only.
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Support {
    #[serde(flatten)]
    pub latest: Share,
    /// Change in the support share since before the discussion.
    pub change_from_baseline: Option<f64>,
    pub neutral_share: f64,
    pub oppose_share: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Sentiment {
    /// -1 to 1.
    pub mean: f64,
    pub baseline_mean: f64,
    pub label: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Score {
    /// 0 to 1.
    pub score: f64,
    pub label: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct MindsChanged {
    pub changed: Share,
    /// Share whose answer moved when simply asked twice.
    pub answer_noise: Option<Share>,
    pub detectable: Option<bool>,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct OptionResult {
    /// Option text for a `choice`, or the group label for an `open` question.
    pub option: String,
    pub count: u32,
    pub share: f64,
    pub change: Option<f64>,
    /// An example answer, for `open` questions.
    pub example: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Decision {
    /// `choice`, `scale` or `open`.
    pub kind: String,
    pub prompt: String,
    /// Options of a `choice`, or groups of answers to an `open` question.
    pub options: Vec<OptionResult>,
    /// Mean of a `scale`.
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub change: Option<f64>,
    /// Range of a `scale`.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Quote {
    pub name: String,
    pub text: String,
    pub stance: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Theme {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// Share of the people who wrote.
    pub share: f64,
    /// Mean stance of those authors, -1 to 1.
    pub lean: f64,
    pub quote: Option<Quote>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SegmentResult {
    pub name: String,
    pub size: u32,
    pub support: Share,
    pub support_change: Option<f64>,
    pub sentiment: f64,
    pub top_decision: Option<String>,
    /// Too few people for percentages to mean much.
    pub counts_only: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Finding {
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Report {
    pub headline: String,
    pub summary: String,
    pub findings: Vec<Finding>,
    pub risks: Vec<String>,
    pub recommendations: Vec<String>,
    pub confidence_note: String,
}

/// The compact form of a run's results.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Summary {
    /// What this is and is not.
    pub basis: String,
    /// The statement people supported or opposed.
    pub proposition: String,
    /// People behind the final numbers.
    pub answered: u32,
    pub planned: u32,
    pub support: Support,
    pub sentiment: Sentiment,
    pub consensus: Score,
    pub polarization: Score,
    /// Null without a discussion.
    pub minds_changed: Option<MindsChanged>,
    pub decisions: Vec<Decision>,
    pub themes: Vec<Theme>,
    pub segments: Vec<SegmentResult>,
    /// Reasons to be careful with these numbers.
    pub warnings: Vec<String>,
    pub report: Option<Report>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Results {
    pub id: String,
    pub name: String,
    pub status: String,
    /// Null when there are no answers yet.
    pub summary: Option<Summary>,
    /// Every metric, only with `detail: "full"`. Its names are camel case, as in the
    /// app's API.
    pub full: Option<Map<String, Value>>,
    pub next: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Post {
    pub seq: u32,
    pub round: u32,
    pub author_id: String,
    pub author: String,
    pub occupation: String,
    /// Author's stance when they wrote it, -1 to 1.
    pub stance: f64,
    pub text: String,
    /// Who this answers, for replies.
    pub reply_to: Option<String>,
    pub replies: u32,
    pub agrees: u32,
    pub disagrees: u32,
    pub theme: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Transcript {
    pub id: String,
    /// Posts that match, over all pages.
    pub total: u32,
    pub offset: u32,
    /// `offset` for the next page. Null when this is the last one.
    pub next_offset: Option<u32>,
    pub posts: Vec<Post>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Difference {
    pub factor: String,
    pub a: Option<String>,
    pub b: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Delta {
    pub a: Share,
    pub b: Share,
    /// `b` minus `a`.
    pub delta: f64,
    /// 95% interval of the difference.
    pub low: f64,
    pub high: f64,
    /// Whether the interval leaves out zero.
    pub clear: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct OptionDelta {
    pub option: String,
    pub change: Delta,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct DecisionDelta {
    pub prompt: String,
    pub options: Vec<OptionDelta>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Comparison {
    pub a: Ref,
    pub b: Ref,
    pub factors: Vec<Difference>,
    /// Other parts of the setup that differ. When not empty, the difference cannot be
    /// put down to the factors alone.
    pub other_differences: Vec<String>,
    pub support: Delta,
    pub decisions: Vec<DecisionDelta>,
    pub note: String,
    pub basis: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Cancelled {
    pub id: String,
    pub status: String,
    pub progress: Progress,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Deleted {
    pub id: String,
    pub name: String,
    pub deleted: bool,
}
