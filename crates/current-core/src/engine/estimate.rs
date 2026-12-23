//! What a configuration will cost, before running it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    population::{BATCH, segment_sizes},
    prompts::MAX_CONTEXT,
};
use crate::{
    model::{OutcomeKind, SimulationConfig},
    report::themes::CHUNK,
};

/// Share of active agents who write something, from typical runs.
const WRITE_RATE: f64 = 0.6;

/// Model calls by step.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CallBreakdown {
    /// Brief and proposition.
    pub prepare: u32,
    /// Personas, eight per call.
    pub population: u32,
    /// First answers.
    pub baseline: u32,
    /// First answers again. 0 when the stability check is off.
    pub stability: u32,
    /// Discussion.
    pub rounds: u32,
    /// Final poll. 0 without rounds.
    pub final_poll: u32,
    /// Themes, and grouping of answers to open questions.
    pub themes: u32,
    /// Written report.
    pub report: u32,
}

/// Agents a segment will get.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SegmentSize {
    /// Segment id.
    pub segment_id: String,
    /// Segment name.
    pub name: String,
    /// Head count.
    pub size: u32,
}

/// Expected cost of a run. Retries come on top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// Model calls in total.
    pub calls: u32,
    /// Calls by step.
    pub breakdown: CallBreakdown,
    /// Rough number of tokens sent.
    pub prompt_tokens: u64,
    /// Rough number of tokens received. Reasoning models use more.
    pub completion_tokens: u64,
    /// Agents active in a round without news.
    pub active_per_round: u32,
    /// Head count per segment. Empty without segments.
    pub segments: Vec<SegmentSize>,
    /// Things to consider before running, such as very small segments.
    pub warnings: Vec<String>,
}

/// Agents active in a round: everyone when there is news, a fixed share otherwise.
pub(super) fn active_in_round(config: &SimulationConfig, round: u32, agents: usize) -> usize {
    if config.events.iter().any(|event| event.round == round) {
        agents
    } else {
        ((config.active_share * agents as f64).round() as usize).clamp(agents.min(1), agents)
    }
}

/// Counts the calls a run will make.
pub fn estimate(config: &SimulationConfig) -> Estimate {
    let n = config.population.size;
    let sizes = segment_sizes(n, &config.population.segments);
    let per = |items: u32, size: usize| items.div_ceil(size as u32);
    let rounds: u32 = (1..=config.rounds)
        .map(|round| active_in_round(config, round, n as usize) as u32)
        .sum();
    let posts = n + (f64::from(rounds) * WRITE_RATE).round() as u32;
    let open = config
        .outcomes
        .iter()
        .filter(|outcome| outcome.kind == OutcomeKind::Open)
        .count() as u32;
    let breakdown = CallBreakdown {
        prepare: 1,
        population: sizes.iter().map(|size| per(*size, BATCH)).sum(),
        baseline: n,
        stability: if config.stability_check { n } else { 0 },
        rounds,
        final_poll: if config.rounds > 0 { n } else { 0 },
        themes: 1 + per(posts, CHUNK) + open * per(n, CHUNK),
        report: 1,
    };
    let b = &breakdown;
    let calls = b.prepare
        + b.population
        + b.baseline
        + b.stability
        + b.rounds
        + b.final_poll
        + b.themes
        + b.report;

    // Typical sizes of each prompt and reply, plus the parts the user wrote.
    let shared = (config.factors.iter())
        .map(|f| f.name.len() + f.value.len() + f.note.as_ref().map_or(0, String::len))
        .chain(
            config
                .outcomes
                .iter()
                .map(|o| o.prompt.len() + o.options.iter().map(String::len).sum::<usize>()),
        )
        .sum::<usize>() as u64
        / 4;
    let context = (config.context.len().min(MAX_CONTEXT) / 4) as u64;
    let cost =
        |calls: u32, prompt: u64, reply: u64| (u64::from(calls) * prompt, u64::from(calls) * reply);
    let parts = [
        cost(b.prepare, 350 + context, 200),
        cost(b.population, 650, 900),
        cost(b.baseline + b.stability, 650 + shared, 130),
        cost(b.rounds, 1150 + shared, 140),
        cost(b.final_poll, 1100 + shared, 150),
        cost(b.themes, 2300, 350),
        cost(b.report, 2500, 900),
    ];

    let segments: Vec<SegmentSize> = config
        .population
        .segments
        .iter()
        .zip(&sizes)
        .map(|(segment, size)| SegmentSize {
            segment_id: segment.id.clone(),
            name: segment.name.clone(),
            size: *size,
        })
        .collect();
    let mut warnings: Vec<String> = segments
        .iter()
        .filter(|segment| segment.size < 3)
        .map(|segment| {
            format!(
                "\"{}\" gets {} {}. Results for fewer than 3 people say very little. Raise its share or the population size.",
                segment.name,
                segment.size,
                if segment.size == 1 { "person" } else { "people" }
            )
        })
        .collect();
    if config.context.chars().count() > MAX_CONTEXT {
        warnings.push(format!(
            "The background is long. Only its first {MAX_CONTEXT} characters are used."
        ));
    }
    Estimate {
        calls,
        prompt_tokens: parts.iter().map(|part| part.0).sum(),
        completion_tokens: parts.iter().map(|part| part.1).sum(),
        active_per_round: active_in_round(config, u32::MAX, n as usize) as u32,
        breakdown,
        segments,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Event, Outcome, Segment};

    #[test]
    fn defaults_match_the_published_formula() {
        let mut config = SimulationConfig {
            stability_check: false,
            ..SimulationConfig::default()
        };
        // 1 + 3 + 24 + 84 + 24 + (1 + 2) + 1
        assert_eq!(estimate(&config).calls, 140);
        config.stability_check = true;
        assert_eq!(estimate(&config).calls, 164);
        config.events = vec![Event {
            round: 3,
            ..Event::default()
        }];
        assert_eq!(estimate(&config).breakdown.rounds, 94);
    }

    #[test]
    fn no_rounds_means_no_final_poll() {
        let config = SimulationConfig {
            rounds: 0,
            stability_check: false,
            outcomes: vec![Outcome {
                kind: OutcomeKind::Open,
                ..Outcome::default()
            }],
            ..SimulationConfig::default()
        };
        // 1 + 3 + 24 + (1 + 1 + 1) + 1
        assert_eq!(estimate(&config).calls, 32);
    }

    #[test]
    fn tiny_segments_are_called_out() {
        let mut config = SimulationConfig::default();
        config.population.segments = [("Big", 95.0), ("Small", 5.0)]
            .map(|(name, share)| Segment {
                name: name.into(),
                share,
                ..Segment::default()
            })
            .to_vec();
        let estimate = estimate(&config);
        assert_eq!(estimate.segments[1].size, 1);
        assert_eq!(estimate.warnings.len(), 1);
        assert!(estimate.warnings[0].contains("\"Small\" gets 1 person"));
    }
}
