//! The parts of the results a model writes: themes, answer groups and the report.

mod digest;
mod escape;
pub(crate) mod export;
mod numbers;
pub(crate) mod themes;
pub(crate) mod written;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::metrics::Quote;

/// What the model that writes the report is told, for the tests of the metrics.
#[cfg(test)]
pub(crate) fn digest(results: &crate::metrics::Results) -> String {
    digest::digest("It is fair.", results)
}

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
    /// Sentences that are not in this report, because the model stated a number in them that
    /// it was not given. 0 for reports from before this was checked.
    #[serde(default)]
    pub left_out: u32,
}

impl Report {
    /// Says that sentences are missing, if there are any.
    fn left_out_note(&self) -> Option<String> {
        left_out(self.left_out)
    }
}

/// Says that so many sentences are missing from a report, if there are any.
pub fn left_out(sentences: u32) -> Option<String> {
    let sentences = match sentences {
        0 => return None,
        1 => "1 sentence was left out of the report".to_owned(),
        several => format!("{several} sentences were left out of the report"),
    };
    Some(format!(
        "{sentences}, because the model stated numbers that the results do not have."
    ))
}
