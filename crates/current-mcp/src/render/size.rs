//! How large an answer may get, and how short its texts become when it would be larger.

use serde::Serialize;

/// Most bytes of one answer, its text and its structured result together. Claude Code, for
/// one, shows a result up to 50,000 characters or 25,000 tokens. Bytes, because one
/// character of some scripts is a token.
pub(crate) const ANSWER: usize = 50_000;
/// Bytes of an answer kept for what stands around its list or its longest part.
pub(crate) const AROUND: usize = 2_000;
/// Lengths to which the texts of a setup are cut when an answer that has no pages would be
/// too large, one after the other until it fits. Only a setup near its limits needs this.
pub(crate) const CUTS: [usize; 4] = [100, 50, 25, 12];

/// How many bytes a value takes up in an answer.
pub(crate) fn size(value: &impl Serialize) -> usize {
    serde_json::to_string(value).map_or(0, |json| json.len())
}

/// Longest quote of a person in a summary and in the text of the full results.
pub(super) const QUOTE: usize = 240;
