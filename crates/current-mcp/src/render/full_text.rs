//! What the full results add to the summary, as text. One function writes one field of them,
//! so that clients which show only the text get the same facts.

use current_core::{
    self as core, Decision, Results,
    words::{fixed, percent, share as known},
};

use super::{
    clip, line,
    numbers::{doubt, missing, responses, signed},
    quoted,
    size::QUOTE,
    word,
};

/// Longest option in the counts by segment, which repeat it for each of them.
const OPTION: usize = 60;

/// Support, stance, mood and consensus at every moment of the run.
pub(super) fn opinion(results: &Results) -> String {
    let mut text = String::from("\n### Opinion over the run\n");
    for point in &results.opinion {
        text.push_str(&format!(
            "- {}: support {}{}, neutral {}, oppose {}, mean stance {}, sentiment {}{}, consensus {}\n",
            line(&point.label),
            known(&point.bands.support),
            doubt(point.bands.support.total > 0 && point.responses.in_doubt),
            known(&point.bands.neutral),
            known(&point.bands.oppose),
            signed(point.bands.mean_stance),
            signed(point.mean_sentiment),
            doubt(point.mean_sentiment.is_some() && point.sentiment_responses.in_doubt),
            point.consensus.score.map_or_else(
                || "no data".to_owned(),
                |score| format!("{}{}", fixed(score, 2), doubt(point.consensus.in_doubt))
            ),
        ));
    }
    text
}

/// How many people went from which side to which.
pub(super) fn moves(results: &Results) -> String {
    let flows: Vec<_> = results
        .minds_changed
        .iter()
        .flat_map(|minds| &minds.flows)
        .filter(|flow| flow.count > 0)
        .map(|flow| format!("{} {} to {}", flow.count, word(flow.from), word(flow.to)))
        .collect();
    if flows.is_empty() {
        return String::new();
    }
    let in_doubt = (results.minds_changed.as_ref()).is_some_and(|minds| minds.in_doubt);
    format!(
        "\nMoves between bands: {}{}.\n",
        flows.join(", "),
        doubt(in_doubt)
    )
}

/// What people said they feel.
pub(super) fn emotions(results: &Results) -> String {
    let emotions: Vec<_> = results
        .sentiment
        .emotions
        .iter()
        .filter(|item| item.share.count > 0)
        .map(|item| format!("{} {}", item.emotion.as_str(), item.share.count))
        .collect();
    if emotions.is_empty() {
        return String::new();
    }
    format!(
        "\nEmotions: {}.{}\n",
        emotions.join(", "),
        missing(&responses(&results.sentiment.emotion_responses))
    )
}

/// The answers to one question in each segment. Nothing for an open question.
pub(super) fn by_segment(decision: &Decision) -> String {
    let mut digits = 1;
    let (prompt, options, segments) = match decision {
        Decision::Choice {
            prompt,
            options,
            segments,
            ..
        } => (prompt, Some(options), segments),
        Decision::Scale {
            prompt,
            segments,
            decimals,
            ..
        } => {
            digits = *decimals;
            (prompt, None, segments)
        }
        Decision::Open { .. } => return String::new(),
    };
    // Without a final poll the counts are 0, which is not that no one chose an option.
    if segments.iter().all(|segment| segment.responses.is_none()) {
        return String::new();
    }
    let mut text = format!("\n{}, by segment:\n", line(prompt));
    for segment in segments {
        let answers = match (options, segment.mean) {
            (Some(options), _) => options
                .iter()
                .zip(&segment.counts)
                .map(|(option, count)| format!("{} {count}", line(&clip(&option.option, OPTION))))
                .collect::<Vec<_>>()
                .join(", "),
            (None, Some(mean)) => format!("mean {}", fixed(mean, digits)),
            (None, None) => "no answers".to_owned(),
        };
        text.push_str(&format!(
            "- {} (n={}): {answers}{}\n",
            line(&segment.segment_name),
            segment.total,
            doubt(segment.total > 0 && segment.responses.is_some_and(|behind| behind.in_doubt))
        ));
    }
    text
}

/// Posts and reactions, in total and by round.
pub(super) fn engagement(results: &Results) -> String {
    let mut text = format!(
        "\nEngagement: {} posts, {} replies, {} reactions.\n",
        results.engagement.posts, results.engagement.replies, results.engagement.reactions
    );
    for round in &results.engagement.rounds {
        text.push_str(&format!(
            "- Round {}: {} of {} active people took part, {} posts, {} replies, {} agree, {} disagree\n",
            round.round,
            round.participants,
            round.active,
            round.posts,
            round.replies,
            round.agrees,
            round.disagrees
        ));
    }
    text
}

/// Who was answered most, and whether they differ from everyone.
pub(super) fn voices(results: &Results) -> String {
    let mut text = String::new();
    if let Some(gap) = &results.voices.gap {
        text.push_str(&format!(
            "\nSupport among people who posted {}, among everyone {}{}.\n",
            known(&gap.posters),
            known(&gap.everyone),
            doubt(gap.in_doubt)
        ));
    }
    if !results.voices.top.is_empty() {
        let voices = results.voices.top.iter().map(|voice| {
            format!(
                "- weighted share {}, {} replies, {} agree, {} disagree, stance {}: {}, {}",
                percent(voice.share),
                voice.replies,
                voice.agrees,
                voice.disagrees,
                signed(voice.stance),
                voice.name,
                voice.occupation
            )
        });
        text.push_str(&format!("\nMost engaged voices. {}\n", quoted(voices)));
    }
    text
}

/// Posts that stand out, with the reason.
pub(super) fn notable(results: &Results) -> String {
    if results.notable_posts.is_empty() {
        return String::new();
    }
    let posts = results.notable_posts.iter().map(|post| {
        let reason = match post.reason {
            core::NotableReason::MostReplies => "most replies",
            core::NotableReason::MostAgreement => "most agreement",
            core::NotableReason::MostDisagreement => "most disagreement",
            core::NotableReason::NextByScore => "next by weighted responses",
        };
        format!(
            "- {reason}, round {}, {} replies, {} agree, {} disagree: {}: {}",
            post.round,
            post.replies,
            post.agrees,
            post.disagrees,
            post.agent_name,
            clip(&post.text, QUOTE)
        )
    });
    format!("\nNotable posts. {}\n", quoted(posts))
}

/// How far the run went and what its answers looked like.
pub(super) fn reliability(results: &Results) -> String {
    let r = &results.reliability;
    format!(
        "\nReliability: {} of {} people answered, {} of steps failed, mean confidence {}, spread of first answers {}, repeated posts {}, unclear answers {}.\n",
        r.answered,
        r.planned,
        percent(r.failed_call_rate),
        r.mean_confidence.map_or_else(
            || "no data".to_owned(),
            |mean| {
                let in_doubt = r.confidence_responses.is_some_and(|behind| behind.in_doubt);
                format!("{}{}", fixed(mean, 2), doubt(in_doubt))
            }
        ),
        r.baseline_spread
            .map_or_else(|| "no data".to_owned(), |spread| fixed(spread, 2)),
        percent(r.repeated_posts),
        r.unclear_answers
    )
}
