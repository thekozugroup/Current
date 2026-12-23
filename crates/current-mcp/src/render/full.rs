//! The full results in parts. A part is small enough for one page, and the parts together are
//! every metric.

use current_core::{Decision, Results};
use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    clip, full_text,
    size::{ANSWER, size},
};

/// Answers without a group that come with one part of an `open` question. A run can leave
/// 200 of them for each of its questions.
const UNGROUPED: usize = 20;
/// As [`CUTS`](super::CUTS), for one part of the full results. Longer than an id, which stays
/// whole.
const PART_CUTS: [usize; 2] = [300, 100];

/// A part of the full results: one field of them, or one or more entries of a field that is
/// a list. `text` holds what the summary leaves out, so that clients which show only the text
/// get the same facts.
#[derive(Serialize)]
pub(crate) struct Part {
    key: String,
    value: Value,
    #[serde(skip)]
    pub(crate) text: String,
}

/// The full results in parts, always the same ones in the same order.
pub(crate) fn parts(results: &Results) -> serde_json::Result<Vec<Part>> {
    let Value::Object(mut fields) = serde_json::to_value(results)? else {
        return Ok(Vec::new());
    };
    fields.remove("decisions");
    // A small one first, because it shares its page with the summary.
    let texts = [
        ("mindsChanged", full_text::moves(results)),
        ("opinion", full_text::opinion(results)),
        ("sentiment", full_text::emotions(results)),
        ("engagement", full_text::engagement(results)),
        ("voices", full_text::voices(results)),
        ("notablePosts", full_text::notable(results)),
        ("reliability", full_text::reliability(results)),
    ];
    let mut parts = Vec::new();
    for (key, text) in texts {
        parts.extend(fields.remove(key).map(|value| Part {
            key: key.to_owned(),
            value,
            text,
        }));
    }
    for decision in &results.decisions {
        let mut text = full_text::by_segment(decision);
        for piece in pieces(decision) {
            parts.push(Part {
                key: "decisions".to_owned(),
                value: Value::Array(vec![serde_json::to_value(piece)?]),
                text: std::mem::take(&mut text),
            });
        }
    }
    parts.extend(fields.into_iter().map(|(key, value)| Part {
        key,
        value,
        text: String::new(),
    }));
    for part in &mut parts {
        for most in PART_CUTS {
            if size(part) <= ANSWER / 2 {
                break;
            }
            cut_texts(&mut part.value, most);
        }
    }
    Ok(parts)
}

/// Cuts every text in a value.
fn cut_texts(value: &mut Value, most: usize) {
    match value {
        Value::String(text) => *text = clip(text, most),
        Value::Array(items) => items.iter_mut().for_each(|item| cut_texts(item, most)),
        Value::Object(fields) => fields.values_mut().for_each(|field| cut_texts(field, most)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Parts as the object they were taken from.
pub(crate) fn joined(parts: Vec<Part>) -> Map<String, Value> {
    let mut whole = Map::new();
    for part in parts {
        match (whole.get_mut(&part.key), part.value) {
            (Some(Value::Array(there)), Value::Array(mut more)) => there.append(&mut more),
            (_, value) => {
                whole.insert(part.key, value);
            }
        }
    }
    whole
}

/// A decision, more than once when it has many answers without a group: each time with the
/// next of them, and with the groups only the first time.
fn pieces(decision: &Decision) -> Vec<Decision> {
    let Decision::Open { ungrouped, .. } = decision else {
        return vec![decision.clone()];
    };
    let mut pieces = Vec::new();
    // At least once, also without such answers.
    for start in (0..ungrouped.len().max(1)).step_by(UNGROUPED) {
        let mut piece = decision.clone();
        if let Decision::Open {
            groups, ungrouped, ..
        } = &mut piece
        {
            if start > 0 {
                groups.clear();
            }
            *ungrouped = ungrouped.drain(..).skip(start).take(UNGROUPED).collect();
        }
        pieces.push(piece);
    }
    pieces
}
