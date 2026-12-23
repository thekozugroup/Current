//! The parts of the results a model writes: themes, answer groups and the report.

pub(crate) mod export;
pub(crate) mod themes;
pub(crate) mod written;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::metrics::Quote;

/// One finding with the posts behind it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// The finding in one short sentence.
    pub title: String,
    /// What supports it.
    pub detail: String,
    /// Posts it rests on. Only posts that exist.
    pub evidence: Vec<Quote>,
}

/// The written report. Describes simulated reactions, never a forecast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// The result in one line.
    pub headline: String,
    /// A short paragraph.
    pub summary: String,
    /// Three to five findings.
    pub findings: Vec<Finding>,
    /// What could go wrong.
    pub risks: Vec<String>,
    /// What to do or check next.
    pub recommendations: Vec<String>,
    /// How sure the reader can be, and why.
    pub confidence_note: String,
}
