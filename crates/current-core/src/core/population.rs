//! Segments that a model suggests for a question.

use super::{Core, endpoint_keys::endpoint, setup::NO_MODEL};
use crate::{
    api::{
        types::{PopulationSuggest, SuggestedPopulation},
        validate,
    },
    engine::{self, prompts},
    error::ApiError,
    model::{Segment, Usage},
    providers::{self, ChatRequest, Role, json},
    util::{new_id, one_line, round_to},
};

impl Core {
    /// Segments that fit a question, suggested by the chosen model.
    pub async fn suggest_population(
        &self,
        request: PopulationSuggest,
    ) -> Result<SuggestedPopulation, ApiError> {
        let mut check = validate::Checker::default();
        check.require(
            !request.question.trim().is_empty(),
            "question",
            "Write the question first, so the segments can fit it.",
        );
        check.require(
            request.count.is_none_or(|count| (2..=8).contains(&count)),
            "count",
            "Choose between 2 and 8 segments.",
        );
        let text = |text: &Option<String>| text.clone().unwrap_or_default();
        check.limit(
            &request.question,
            validate::QUESTION,
            "question",
            "the question",
        );
        check.limit(
            &text(&request.context),
            validate::BACKGROUND,
            "context",
            "the background",
        );
        check.limit(
            &text(&request.audience),
            validate::AUDIENCE,
            "audience",
            "the audience",
        );
        check.model(&text(&request.model), "model", validate::KEEP_KEYS);
        check.finish()?;
        let provider = self.store.provider(&request.provider_id)?;
        let secrets = self.secrets.get(&provider.id)?;
        let model = request
            .model
            .filter(|model| !model.trim().is_empty())
            .unwrap_or(provider.default_model.clone());
        if model.is_empty() {
            return Err(ApiError::invalid_field("model", NO_MODEL));
        }
        let client = providers::connect(endpoint(&provider, &secrets, self.options.retry)?)?;
        let (system, user) = prompts::suggest_segments(
            &request.question,
            request.context.as_deref().unwrap_or_default(),
            request.audience.as_deref().unwrap_or_default(),
            request.count,
        );
        let chat = ChatRequest {
            model,
            system,
            turns: vec![(Role::User, user)],
            temperature: engine::STEADY,
            max_tokens: 2048,
            json: true,
        };
        let segments = json::ask(client.as_ref(), chat, &mut Usage::default(), read_segments)
            .await
            .map_err(ApiError::from);
        let segments = self.store.trace.noted("suggesting segments", segments)?;
        Ok(SuggestedPopulation { segments })
    }
}

fn read_segments(value: &serde_json::Value) -> Result<Vec<Segment>, String> {
    let items = value
        .as_array()
        .or_else(|| value["segments"].as_array())
        .ok_or("the key \"segments\" with a list is missing")?;
    let mut segments: Vec<Segment> = items
        .iter()
        .filter_map(|item| {
            let name = one_line(item["name"].as_str()?);
            let share = item["share"].as_f64().or_else(|| {
                let text = item["share"].as_str()?;
                text.trim().trim_end_matches('%').trim().parse().ok()
            });
            (!name.is_empty()).then(|| Segment {
                id: new_id(),
                name,
                description: one_line(item["description"].as_str().unwrap_or_default()),
                share: share.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(0.0),
            })
        })
        .take(12)
        .collect();
    if segments.len() < 2 {
        return Err("fewer than two segments have a \"name\"".to_owned());
    }
    let total: f64 = segments.iter().map(|s| s.share).sum();
    let count = segments.len() as f64;
    for segment in &mut segments {
        segment.share = if total > 0.0 {
            round_to(segment.share / total * 100.0, 0)
        } else {
            round_to(100.0 / count, 0)
        };
    }
    // Rounding can leave a point or two over. The largest segment takes them.
    let rest = 100.0 - segments.iter().map(|s| s.share).sum::<f64>();
    if let Some(largest) = segments
        .iter_mut()
        .max_by(|a, b| a.share.total_cmp(&b.share))
    {
        largest.share += rest;
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn suggested_shares_always_total_100() {
        let read = |shares: [serde_json::Value; 3]| {
            let items: Vec<_> = shares
                .iter()
                .enumerate()
                .map(|(i, share)| json!({"name": format!("S{i}"), "share": share}))
                .collect();
            read_segments(&json!({"segments": items})).unwrap()
        };
        for shares in [
            [json!(33.3), json!(33.3), json!(33.3)],
            [json!("50%"), json!("30 %"), json!("40")],
            [json!(null), json!(0), json!("many")],
            [json!(0.5), json!(0.25), json!(0.25)],
        ] {
            let total: f64 = read(shares).iter().map(|s| s.share).sum();
            assert_eq!(total, 100.0);
        }
        assert!(read_segments(&json!({"segments": [{"name": "One"}]})).is_err());
    }
}
