//! What a configuration will cost, before running it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    population::{BATCH, segment_sizes},
    prompts::MAX_CONTEXT,
};
use crate::{
    api::validate::grouped,
    error::FieldError,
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
    /// Creating people, eight per call.
    pub population: u32,
    /// First answers.
    pub baseline: u32,
    /// First answers again. 0 when first answers are not asked twice.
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

/// Expected cost of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// Model calls planned in total: one for each step. Second questions come on top, see
    /// `secondQuestionCalls`.
    pub calls: u32,
    /// Most calls that second questions can add. Someone whose answer is missing something
    /// or is unclear is asked once more, so this is one for each person in each poll, one
    /// for each person online in a round, one for the brief and one for the report. 0 in the
    /// best case.
    pub second_question_calls: u32,
    /// Requests the run cannot pass without retries, whatever the model replies: every step
    /// asked twice, all people created twice and everyone online posting in every round.
    /// This is the figure `maxCalls` of `simulations/run` is compared with. Requests that
    /// fail and are sent again come on top.
    pub max_calls: u32,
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
    /// Everything `simulations/run` would refuse this setup for. Empty when it can run.
    pub problems: Vec<FieldError>,
    /// Whether there are no problems.
    pub ready: bool,
}

/// Agents active in a round: everyone when there is news, a fixed share otherwise.
pub(super) fn active_in_round(config: &SimulationConfig, round: u32, agents: usize) -> usize {
    if config.events.iter().any(|event| event.round == round) {
        agents
    } else {
        ((config.active_share * agents as f64).round() as usize).clamp(agents.min(1), agents)
    }
}

/// Counts the calls a run will make. `problems` are what keeps the setup from running.
pub(crate) fn estimate(config: &SimulationConfig, problems: Vec<FieldError>) -> Estimate {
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
    let second_question_calls =
        b.prepare + b.baseline + b.stability + b.rounds + b.final_poll + b.report;
    // People the first pass left out are written in a second one, themes are made from every
    // post, and each of these steps can ask twice.
    let most_steps =
        calls - b.themes + b.population + 1 + per(n + rounds, CHUNK) + open * per(n, CHUNK);
    let max_calls = 2 * most_steps;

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
    let mut warnings: Vec<String> = small_segments(&segments).into_iter().collect();
    if config.context.chars().count() > MAX_CONTEXT {
        warnings.push(format!(
            "The background is long. Only its first {} characters are used.",
            grouped(MAX_CONTEXT)
        ));
    }
    Estimate {
        calls,
        second_question_calls,
        max_calls,
        prompt_tokens: parts.iter().map(|part| part.0).sum(),
        completion_tokens: parts.iter().map(|part| part.1).sum(),
        active_per_round: active_in_round(config, u32::MAX, n as usize) as u32,
        breakdown,
        segments,
        warnings,
        ready: problems.is_empty(),
        problems,
    }
}

/// One warning for all segments that are too small to say much.
fn small_segments(segments: &[SegmentSize]) -> Option<String> {
    let small: Vec<(usize, &SegmentSize)> = segments
        .iter()
        .enumerate()
        .filter(|(_, segment)| segment.size < 3)
        .collect();
    match small.as_slice() {
        [] => None,
        [(index, only)] => {
            let name = if only.name.is_empty() {
                format!("Segment {}", index + 1)
            } else {
                format!("“{}”", only.name)
            };
            let people = if only.size == 1 { "person" } else { "people" };
            Some(format!(
                "{name} gets {} {people}, which says very little. Raise its share or add people.",
                only.size
            ))
        }
        several => Some(format!(
            "{} segments get fewer than 3 people each, which says very little. Add people or use fewer segments.",
            several.len()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estimate(config: &SimulationConfig) -> Estimate {
        super::estimate(config, Vec::new())
    }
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
    fn everyone_is_online_in_the_round_with_the_news() {
        let config = SimulationConfig {
            events: [2, 6]
                .map(|round| Event {
                    round,
                    ..Event::default()
                })
                .to_vec(),
            ..SimulationConfig::default()
        };
        let online = [1, 2, 3, 4, 5, 6].map(|round| active_in_round(&config, round, 24));
        assert_eq!(online, [14, 24, 14, 14, 14, 24]);
    }

    /// Each part is its calls times the typical size of one, so a part that is left out or
    /// counted twice changes the sum.
    #[test]
    fn tokens_add_up_over_every_part() {
        let mut config = SimulationConfig::default();
        let first = estimate(&config);
        // 1 x 350 + 3 x 650 + (24 + 24) x 650 + 84 x 1,150 + 24 x 1,100 + 3 x 2,300 + 2,500
        assert_eq!(first.prompt_tokens, 165_900);
        // 1 x 200 + 3 x 900 + (24 + 24) x 130 + 84 x 140 + 24 x 150 + 3 x 350 + 900
        assert_eq!(first.completion_tokens, 26_450);

        // 4,000 characters of background are read once, 400 of a question by everyone.
        config.context = "a".repeat(4_000);
        config.outcomes = vec![Outcome {
            prompt: "b".repeat(400),
            ..Outcome::default()
        }];
        let second = estimate(&config);
        assert_eq!(
            second.prompt_tokens - first.prompt_tokens,
            1_000 + 100 * (24 + 24 + 84 + 24)
        );
        assert_eq!(second.completion_tokens, first.completion_tokens);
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
        let says_little = "which says very little. Raise its share or add people.";
        assert_eq!(
            estimate.warnings,
            [format!("“Small” gets 1 person, {says_little}")]
        );

        config.population.segments[1].name.clear();
        config.population.segments[1].share = 10.0;
        assert_eq!(
            super::estimate(&config, Vec::new()).warnings,
            [format!("Segment 2 gets 2 people, {says_little}")]
        );

        config.population.segments.clear();
        config.context = "é".repeat(12_001);
        assert_eq!(
            super::estimate(&config, Vec::new()).warnings,
            ["The background is long. Only its first 12,000 characters are used."]
        );
        config.context.pop();
        assert!(super::estimate(&config, Vec::new()).warnings.is_empty());

        config.population.segments = vec![
            Segment {
                share: 1.0,
                ..Segment::default()
            };
            12
        ];
        config.population.size = 24;
        assert_eq!(
            super::estimate(&config, Vec::new()).warnings,
            [
                "12 segments get fewer than 3 people each, which says very little. Add people or use fewer segments."
            ]
        );
    }

    #[test]
    fn the_most_a_run_can_take_counts_every_second_question() {
        let config = SimulationConfig {
            stability_check: true,
            ..SimulationConfig::default()
        };
        let estimate = estimate(&config);
        // 1 + 24 + 24 + 84 + 24 + 1
        assert_eq!(estimate.second_question_calls, 158);
        // 2 x (1 + 2 x 3 + 24 + 24 + 84 + 24 + (1 + 3) + 1)
        assert_eq!(estimate.max_calls, 336);
    }
}
