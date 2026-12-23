//! What a reply left open, and what a second one adds to it.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::providers::json::Gap;

/// What a reply left open: the key and what is allowed there.
pub(super) type Open = BTreeMap<String, String>;

pub(super) fn gap(open: &Open) -> Option<Gap> {
    let list: Vec<String> = open
        .iter()
        .map(|(key, allowed)| format!("\"{key}\" must be {allowed}"))
        .collect();
    (!list.is_empty()).then(|| Gap {
        reason: list.join("; "),
        keys: open.keys().cloned().collect(),
    })
}

/// Whether a reply to the second question has any of the keys it asked for.
pub(super) fn has_any(value: &Value, allowed: &Open) -> bool {
    allowed.keys().any(|key| !value[key.as_str()].is_null())
}

/// Points that both replies left open.
pub(super) fn still_open(first: Open, second: &Open) -> Open {
    first
        .into_iter()
        .filter(|(key, _)| second.contains_key(key))
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn allowed(keys: &[&str]) -> Open {
        keys.iter()
            .map(|key| ((*key).to_owned(), "a word".to_owned()))
            .collect()
    }
}
