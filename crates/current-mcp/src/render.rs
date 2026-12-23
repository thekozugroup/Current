//! What an agent reads: the text blocks of the answers, and the results they are made from.
//!
//! - [`words`]: cleaning and quoting what a model or an endpoint wrote.
//! - [`size`](mod@size): how large an answer may get.
//! - [`numbers`]: numbers, who is behind them and how sure they are.
//! - [`caution`]: what is said before any number.
//! - [`summary`](mod@summary): the short form of the results, as data.
//! - [`summary_text`](mod@summary_text): the same as Markdown.
//! - [`full`]: the full results in parts that fit into pages.
//! - [`full_text`]: the text of those parts.

use serde::Serialize;

mod caution;
mod full;
mod full_text;
mod numbers;
mod size;
mod summary;
mod summary_text;
mod words;

pub(crate) use caution::{BASIS, unusable, warned};
pub(crate) use full::{joined, parts};
pub(crate) use numbers::{percent, points, responses, share};
pub(crate) use size::{ANSWER, AROUND, CUTS, size};
pub(crate) use summary::summary;
pub(crate) use summary_text::summary_text;
pub(crate) use words::{clip, line, quoted, visible};

/// The word an enum serialises to, so that a text says what the structured result says.
pub(crate) fn word(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}
