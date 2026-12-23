//! Request and response bodies of the routes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    error::ErrorReason,
    metrics::{Bands, Headline},
    model::{
        Action, Agent, AgentState, CopiedFrom, Emotion, Follow, Post, PostKind, Progress,
        ProviderKind, ProviderWarning, Segment, Simulation, SimulationConfig, SimulationStatus,
        Space, Stage, Usage,
    },
};

/// Body of a route that takes nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Empty {}

/// A setup in a request. Fields left out take their defaults.
#[derive(TS)]
#[ts(type = "Partial<SimulationConfig>")]
#[allow(dead_code, reason = "only its type is used, in the contract")]
struct ConfigDraft;

/// Names one record.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IdRequest {
    /// Record id.
    pub id: String,
}

/// Confirms a deletion.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Deleted {
    /// Id of the deleted record.
    pub id: String,
}

/// About this installation.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Version of Current.
    pub version: String,
    /// Folder with the database and keys file.
    pub data_dir: String,
    /// Whether there is no space and no endpoint yet, and so no simulation either.
    pub empty: bool,
    /// Simulations that this program runs right now. Quitting it ends them. Runs of the MCP
    /// server are not among them and go on.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub own_runs: Vec<String>,
}

/// What came of stopping every run.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunsStopped {
    /// Simulations whose runs have not stored their end within the time. Empty when all are
    /// over.
    pub still_running: Vec<String>,
}

/// Where the sample is.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SampleLoaded {
    /// Sample space.
    pub space_id: String,
    /// Sample simulation.
    pub simulation_id: String,
    /// False when it was there already.
    pub created: bool,
}

/// Asks for the lists of spaces and simulations.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct LibraryRequest {
    /// The `version` of the answer the caller has. Without it, everything comes.
    pub since: Option<String>,
}

/// The lists of spaces and simulations, or what changed in them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    /// Names this state of the lists. Send it as `since` next time.
    pub version: String,
    /// Whether `simulations` has every simulation. It does without `since`, and after one was
    /// deleted. Otherwise it has the new and changed ones, to put in by id.
    pub whole: bool,
    /// Every space, oldest first. Null when nothing changed.
    pub spaces: Option<Vec<Space>>,
    /// Simulations without their setup, newest first by `createdAt`. Empty when nothing
    /// changed.
    pub simulations: Vec<SimulationSummary>,
}

/// Creates a space.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SpaceCreate {
    /// Name, up to 80 characters.
    pub name: String,
    /// Notes.
    pub description: Option<String>,
}

/// Changes a space. Fields left out stay as they are.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SpaceUpdate {
    /// Space id.
    pub id: String,
    /// New name.
    pub name: Option<String>,
    /// New notes. An empty string clears them.
    pub description: Option<String>,
}

/// Values for a provider. All are optional so that the same shape works for creating,
/// changing and testing one. Creating needs `name`, `kind` and `baseUrl`.
#[derive(Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct ProviderDraft {
    /// Display name.
    pub name: Option<String>,
    /// Wire protocol.
    pub kind: Option<ProviderKind>,
    /// Base URL, for example `http://localhost:11434/v1`.
    pub base_url: Option<String>,
    /// Model used when a simulation does not name one.
    pub default_model: Option<String>,
    /// Models offered in pickers.
    pub models: Option<Vec<String>>,
    /// All extra headers. Values are kept with the API keys and read as `[hidden]`, except
    /// for a few harmless names. Send `[hidden]` to keep a stored value.
    pub headers: Option<BTreeMap<String, String>>,
    /// API key to save. An empty string removes it. Never returned by any route.
    pub api_key: Option<String>,
    /// Environment variable to read the key from. An empty string clears it. A saved
    /// key wins over it.
    pub api_key_env: Option<String>,
    /// Seconds to wait for one reply, 5 to 1800. Defaults to 120.
    pub timeout_secs: Option<u32>,
}

impl std::fmt::Debug for ProviderDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderDraft")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "[hidden]"))
            .finish_non_exhaustive()
    }
}

/// Changes a provider. Fields left out stay as they are.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUpdate {
    /// Provider id.
    pub id: String,
    /// New values.
    #[serde(flatten)]
    pub changes: ProviderDraft,
    /// The new host that may get the stored key, as `host` of the refusal names it. Without
    /// it, a change that would send the stored key to another host is refused.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub send_key_to: Option<String>,
}

/// Names an endpoint to talk to: a saved provider, unsaved form values, or a saved
/// provider with unsaved changes on top.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct ProviderProbe {
    /// Saved provider.
    pub id: Option<String>,
    /// Unsaved values.
    pub draft: Option<ProviderDraft>,
    /// Model to test. Defaults to the provider's default. When there is none either, the test
    /// checks only the address and the key.
    pub model: Option<String>,
    /// The new host that may get the stored key, as `host` of the refusal names it. Without
    /// it, nothing is sent when the draft names another host than the saved endpoint.
    pub send_key_to: Option<String>,
}

/// Outcome of a connection test.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestResult {
    /// Whether the endpoint replied as it should.
    pub ok: bool,
    /// Model that was asked. Empty when the test was without one.
    pub model: String,
    /// What a test without a model says about the key: true when the endpoint accepts it,
    /// false when that stayed open, mostly because it lists its models to anyone. A wrong key
    /// then shows only with a model. Null when there is no key, when a model replied, and when the test failed.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub key_checked: Option<bool>,
    /// Time to the reply.
    pub latency_ms: u32,
    /// What went wrong, in Current's words. Null when it worked.
    pub error: Option<String>,
    /// What exactly went wrong, for code to branch on. Null when nothing depends on it.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub error_reason: Option<ErrorReason>,
    /// What the endpoint said about it, in its own words, up to 300 characters. Null when
    /// it said nothing.
    pub remote_text: Option<String>,
    /// Something to know even when it worked, such as what is sent unencrypted. Null when
    /// there is nothing.
    pub warning: Option<String>,
    /// The parts of `warning`, each with a word for code to branch on.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<ProviderWarning>>")]
    pub warnings: Vec<ProviderWarning>,
}

/// Models an endpoint offers.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelList {
    /// Models for conversation, the newest first where the endpoint gives dates, by name if not.
    pub models: Vec<String>,
    /// Something to know although it worked, as in a connection test. Null when there is
    /// nothing.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub warning: Option<String>,
    /// The parts of `warning`, each with a word for code to branch on.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<ProviderWarning>>")]
    pub warnings: Vec<ProviderWarning>,
}

/// Which simulations to list.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SimulationListRequest {
    /// Only this space. All spaces when left out.
    pub space_id: Option<String>,
}

/// A simulation without its setup, for lists. Newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SimulationSummary {
    /// Record id.
    pub id: String,
    /// Space it belongs to.
    pub space_id: String,
    /// Display name.
    pub name: String,
    /// Goes up with every change to the name, the setup or the space, and
    /// with every start.
    pub revision: u32,
    /// Where it is in its life.
    pub status: SimulationStatus,
    /// What it asks.
    pub question: String,
    /// How far the run has come.
    pub progress: Progress,
    /// Rounds it has.
    pub rounds: u32,
    /// Agents it has.
    pub population_size: u32,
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
    /// Key numbers of a run that is over. Null before that, and when it ended without
    /// answers.
    pub headline: Option<Headline>,
    /// The simulation this one was copied from. Null when it is no copy, or the original is
    /// deleted.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub copied_from: Option<CopiedFrom>,
    /// Whether this is the bundled example.
    pub sample: bool,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub updated_at: String,
    /// RFC 3339 UTC.
    pub started_at: Option<String>,
    /// RFC 3339 UTC.
    pub finished_at: Option<String>,
}

/// Creates a draft.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SimulationCreate {
    /// Space to put it in.
    pub space_id: String,
    /// Name, up to 120 characters.
    pub name: String,
    /// Setup. Fields left out take their defaults, and missing ids are filled in.
    #[ts(as = "Option<ConfigDraft>")]
    pub config: Option<SimulationConfig>,
    /// A key of the caller's choice, up to 128 characters. When a simulation with this key
    /// exists, it is returned unchanged and nothing is created, so a request can be sent
    /// again without harm.
    pub external_key: Option<String>,
}

/// Changes a simulation. Name and space can always change. The setup can change until
/// the simulation has run to completion. Changing the setup of a failed or cancelled
/// simulation deletes what that run collected and makes it a draft again.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SimulationUpdate {
    /// Simulation id.
    pub id: String,
    /// New name.
    pub name: Option<String>,
    /// Space to move it to.
    pub space_id: Option<String>,
    /// Whole new setup. Fields left out go back to their defaults.
    #[ts(as = "Option<ConfigDraft>")]
    pub config: Option<SimulationConfig>,
    /// The `revision` this change was made for. When the simulation has another one by
    /// now, the request fails with `conflict` and nothing is written.
    pub expected_revision: Option<u32>,
}

/// Starts a run.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct RunRequest {
    /// Simulation id.
    pub id: String,
    /// The `revision` to run. When the simulation has another one by now, the request fails
    /// with `conflict` and nothing starts.
    pub expected_revision: Option<u32>,
    /// Most requests this run may send to the endpoint, retries included. When `maxCalls` of
    /// the estimate for the setup that would run is above it, the request fails with
    /// `over_limit` and nothing starts. A run that has sent this many and needs another one
    /// ends as `failed` and keeps what it has.
    pub max_calls: Option<u32>,
}

/// A simulation, and whether the request created it.
#[derive(Debug, Clone, PartialEq)]
pub struct SimulationMade {
    /// The new simulation, or the one that already had the external key.
    pub simulation: Simulation,
    /// False when it was there already.
    pub created: bool,
}

/// A space, and whether the request created it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceFound {
    /// The space.
    pub space: Space,
    /// False when it was there already.
    pub created: bool,
}

/// Copies a setup into a new draft.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SimulationDuplicate {
    /// Simulation to copy.
    pub id: String,
    /// Name of the copy. Defaults to "Copy of" and the original's name, or "Copy 2 of" and so
    /// on when that is taken. Copies then differ at the front, where a long name is not cut.
    pub name: Option<String>,
    /// Space for the copy. Defaults to the original's.
    pub space_id: Option<String>,
    /// A key of the caller's choice for the copy, as in `simulations/create`: when a
    /// simulation with this key exists, it is returned unchanged and nothing is copied.
    pub external_key: Option<String>,
}

/// State of a run, cheap enough to poll every second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunState {
    /// Simulation id.
    pub id: String,
    /// Where it is in its life.
    pub status: SimulationStatus,
    /// The simulation's `revision`. `simulations/run` answers with the one its start made,
    /// to send as `expectedRevision` with the next change.
    pub revision: u32,
    /// How far it has come.
    pub progress: Progress,
    /// Cost so far.
    pub usage: Usage,
    /// Key numbers of a run that is over. Null before that, and when it ended without
    /// answers.
    pub headline: Option<Headline>,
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
}

/// Setup to estimate: a saved simulation, a setup, or changes to a saved one.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct EstimateRequest {
    /// Simulation the setup belongs to, if it is saved. Adds a warning when the question or
    /// a factor value changed since the user's statement was written.
    pub id: Option<String>,
    /// Setup. It does not have to be complete. Without it, the setup saved under `id` counts.
    #[ts(as = "Option<ConfigDraft>")]
    pub config: Option<SimulationConfig>,
}

/// An agent's view in a graph frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GraphState {
    /// Agent id.
    pub agent_id: String,
    /// Stance, -1 to 1. Null when they never took a clear position.
    pub stance: Option<f64>,
    /// Sentiment, -1 to 1. Null when they gave none.
    pub sentiment: Option<f64>,
    /// Main emotion. Null when they gave none.
    pub emotion: Option<Emotion>,
    /// What they did in this frame.
    pub action: Action,
}

/// How one agent engaged with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs, reason = "the names say it")]
pub enum InteractionKind {
    Reply,
    Agree,
    Disagree,
}

/// An edge drawn for one round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Interaction {
    /// Who acted.
    pub from_id: String,
    /// Whose post it was about.
    pub to_id: String,
    /// What they did.
    pub kind: InteractionKind,
    /// The post it was about.
    pub post_id: String,
}

/// The population at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GraphFrame {
    /// `baseline`, `round` or `final`.
    pub stage: Stage,
    /// Round number. 0 for the baseline.
    pub round: u32,
    /// Label for the scrubber.
    pub label: String,
    /// News that arrived in this round.
    pub events: Vec<String>,
    /// Agents by band.
    pub bands: Bands,
    /// Every agent that has a view, including those carried forward.
    pub states: Vec<GraphState>,
    /// Replies and reactions of this round.
    pub interactions: Vec<Interaction>,
}

/// Where to draw an agent. The same on every call and in every frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    /// Agent id.
    pub agent_id: String,
    /// Centre from the left edge, 0 to 1. Meant for an area half as wide again as high.
    pub x: f64,
    /// Centre from the top edge, 0 to 1.
    pub y: f64,
    /// Agents who follow this one.
    pub followers: u32,
}

/// Which graph to return, and which part of it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct GraphRequest {
    /// Simulation id.
    pub id: String,
    /// The `run` of the graph the caller has.
    pub run: Option<String>,
    /// How many of its frames the caller has. Frames do not change, so only later ones come.
    /// Without it, or when `run` is another one by now, the whole graph comes.
    pub after: Option<u32>,
}

/// Agents, who follows whom, and every moment of the run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    /// Simulation id.
    pub simulation_id: String,
    /// Agents.
    pub agents: Vec<Agent>,
    /// Position and follower count of every agent, in the order of `agents`. People of one
    /// segment are together, and those who follow each other are closer.
    pub layout: Vec<GraphNode>,
    /// Segments, for names and grouping.
    pub segments: Vec<Segment>,
    /// Follow links.
    pub follows: Vec<Follow>,
    /// Baseline, each round, then the final poll. Without the first `after` ones.
    pub frames: Vec<GraphFrame>,
    /// Tells this run from an earlier or a later one of the same simulation. Send it back
    /// with `after`.
    #[serde(default)]
    #[ts(optional, as = "Option<String>")]
    pub run: String,
    /// How many frames are left out because the caller has them. When it is above 0, `agents`,
    /// `layout`, `segments` and `follows` are empty: they are as in the graph the caller has.
    #[serde(default)]
    #[ts(optional, as = "Option<u32>")]
    pub after: u32,
    /// How many frames the run has so far, those left out included.
    #[serde(default)]
    #[ts(optional, as = "Option<u32>")]
    pub frame_count: u32,
}

/// Which posts to return.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PostsRequest {
    /// Simulation id.
    pub id: String,
    /// Only this round. 0 is the first answers.
    pub round: Option<u32>,
    /// Only this author.
    pub agent_id: Option<String>,
    /// Only this theme. `other` for posts without one.
    pub theme_id: Option<String>,
    /// Only posts or only replies.
    pub kind: Option<PostKind>,
    /// Skip this many.
    pub offset: Option<u32>,
    /// Return at most this many, up to 1000. Defaults to 200.
    pub limit: Option<u32>,
}

/// The post a reply answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ParentPost {
    /// Post id.
    pub id: String,
    /// Author's id.
    pub agent_id: String,
    /// Author's name.
    pub agent_name: String,
    /// Text, shortened.
    pub excerpt: String,
}

/// A post with what is needed to show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PostView {
    /// The post.
    #[serde(flatten)]
    pub post: Post,
    /// Author's name.
    pub agent_name: String,
    /// Author's occupation.
    pub occupation: String,
    /// Author's segment, if any.
    pub segment_id: Option<String>,
    /// Author's stance when they wrote it. Null when they had not taken a clear one.
    pub stance: Option<f64>,
    /// What it answers. Null for a new post.
    pub parent: Option<ParentPost>,
    /// Replies from others.
    pub replies: u32,
    /// Agreements from others.
    pub agrees: u32,
    /// Disagreements from others.
    pub disagrees: u32,
}

/// Posts in the order they were written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PostList {
    /// This page.
    pub posts: Vec<PostView>,
    /// Posts that match, over all pages.
    pub total: u32,
}

/// Names one agent of a simulation.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentRequest {
    /// Simulation id.
    pub id: String,
    /// Agent id.
    pub agent_id: String,
}

/// A link to another agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentRef {
    /// Agent id.
    pub id: String,
    /// Name.
    pub name: String,
}

/// An agent's answer to an open question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentOpenAnswer {
    /// Which outcome.
    pub outcome_id: String,
    /// The question.
    pub prompt: String,
    /// What they said.
    pub text: String,
}

/// Everything about one agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentDetail {
    /// Who they are.
    pub agent: Agent,
    /// Name of their segment, if any.
    pub segment_name: Option<String>,
    /// Baseline, each round, then the final poll. Leaves out the first answers asked a second time.
    pub trajectory: Vec<AgentState>,
    /// What they wrote.
    pub posts: Vec<PostView>,
    /// Answers to open questions.
    pub open_answers: Vec<AgentOpenAnswer>,
    /// Who they follow.
    pub following: Vec<AgentRef>,
    /// Who follows them.
    pub followers: Vec<AgentRef>,
}

/// Asks the model for segments that fit a question.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PopulationSuggest {
    /// What the user wants to learn.
    pub question: String,
    /// Background.
    pub context: Option<String>,
    /// Who should be asked, in the user's words.
    pub audience: Option<String>,
    /// Provider to ask.
    pub provider_id: String,
    /// Model to ask. Defaults to the provider's.
    pub model: Option<String>,
    /// How many segments, 2 to 8. The model picks 3 to 5 when left out.
    pub count: Option<u32>,
}

/// Suggested segments, ready to edit. Shares add up to 100.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedPopulation {
    /// Segments.
    pub segments: Vec<Segment>,
}

/// Names two simulations to compare. Differences are `b - a`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CompareRequest {
    /// First simulation, usually the original.
    pub a: String,
    /// Second simulation, usually the variation.
    pub b: String,
}

/// File type of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// A readable report.
    Markdown,
    /// Setup, results, agents, posts and answers.
    Json,
}

/// Exports a simulation.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    /// Simulation id.
    pub id: String,
    /// File type.
    pub format: ExportFormat,
}

/// A file for the caller to save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExportedFile {
    /// Suggested file name.
    pub file_name: String,
    /// Media type.
    pub media_type: String,
    /// Text of the file.
    pub content: String,
}
