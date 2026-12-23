//! The parts of a run that are read one at a time: a page of posts, and one person. The storage
//! puts them together, and the API hands them out as they are.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{Agent, AgentState, Post, PostKind};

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
