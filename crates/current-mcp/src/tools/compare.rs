//! `compare_simulations`: the difference between two runs, and what it can come from.

use current_core::{
    Comparison, Results, Simulation,
    words::{difference, fixed, interval},
};

use super::{Reply, reply};
use crate::{
    error::ToolError,
    input,
    output::{self, Caveat},
    render::{self, ANSWER, AROUND, BASIS, CUTS, clip, line, percent, size, word},
    server::Server,
};

const POINTS: &str = " points";
const NO_ANSWERS: &str = "no clear answers";
/// Room for the reason in front of a question that is not compared.
const REASON: usize = 75;

pub(super) fn compare(server: &Server, args: input::Compare) -> Result<Reply, ToolError> {
    let [a, b] = server
        .core
        .comparable(&args.a, &args.b)
        .map_err(|mut error| {
            // It can hold the name of a simulation.
            for field in &mut error.fields {
                field.message = line(&field.message);
            }
            error
        })?;
    let comparison = current_core::compare((&a.0, &a.1), (&b.0, &b.1));
    let mut result = compared(&a, &b, comparison);
    let mut text = comparison_text(&result);
    for most in CUTS {
        if size(&text) + size(&result) <= ANSWER - AROUND {
            break;
        }
        shorten(&mut result, most);
        text = comparison_text(&result);
    }
    reply(text, &result)
}

type Run = (Simulation, Results);

fn compared(a: &Run, b: &Run, comparison: Comparison) -> output::Comparison {
    let sides = [side(a), side(b)];
    let warning = not_alike(&sides);
    let unusable = [a, b].into_iter().filter_map(why_unusable).collect();
    let [a, b] = sides;
    output::Comparison {
        unusable,
        warning,
        a,
        b,
        factors: comparison.factors.into_iter().map(factor).collect(),
        other_differences: comparison.other_differences,
        support: delta(&comparison.support),
        support_responses: pair(&comparison.support_responses),
        caveat: comparison.caveat.map(Caveat::from),
        decisions: comparison.decisions.into_iter().map(decision).collect(),
        scales: comparison.scales.into_iter().map(scale).collect(),
        not_compared: comparison
            .not_compared
            .into_iter()
            .map(|left_out| output::NotCompared {
                prompt: left_out.prompt,
                reason: left_out.reason.into(),
                message: left_out.message,
            })
            .collect(),
        differences: comparison.differences,
        note: comparison.note,
        chance_note: comparison.chance_note,
        basis: BASIS.to_owned(),
    }
}

fn side((simulation, results): &Run) -> output::Side {
    output::Side {
        id: simulation.id.clone(),
        name: simulation.name.clone(),
        status: simulation.status.into(),
        answered: results.answered,
        planned: simulation.config.population.size,
        unusable: results.unusable(),
    }
}

/// The reasons not to use one side, with its name.
fn why_unusable((simulation, results): &Run) -> Option<String> {
    let reasons = render::unusable(results);
    (!reasons.is_empty()).then(|| format!("“{}”: {}", simulation.name, reasons.join(" ")))
}

/// Said when a run did not finish.
fn not_alike(sides: &[output::Side; 2]) -> Option<String> {
    let partial: Vec<_> = sides
        .iter()
        .filter(|side| side.status != input::Status::Completed)
        .map(|side| {
            format!(
                "“{}” is {} ({} of {} people answered)",
                line(&side.name),
                word(side.status),
                side.answered,
                side.planned
            )
        })
        .collect();
    (!partial.is_empty()).then(|| {
        format!(
            "Not like with like: {}. A difference can come from that alone.",
            partial.join(", and ")
        )
    })
}

fn factor(factor: current_core::FactorDifference) -> output::Difference {
    output::Difference {
        factor: factor.name,
        a: factor.a,
        b: factor.b,
    }
}

fn decision(decision: current_core::DecisionDelta) -> output::DecisionDelta {
    let options = decision.options.into_iter();
    output::DecisionDelta {
        prompt: decision.prompt,
        options: options
            .map(|option| output::OptionDelta {
                change: delta(&option.change),
                option: option.option,
            })
            .collect(),
        responses: pair(&decision.responses),
        caveat: decision.caveat.map(Caveat::from),
    }
}

fn scale(scale: current_core::ScaleDelta) -> output::ScaleDelta {
    output::ScaleDelta {
        responses: pair(&scale.responses),
        caveat: scale.caveat.map(Caveat::from),
        prompt: scale.prompt,
        min: scale.min,
        max: scale.max,
        decimals: scale.decimals,
        a: scale.a,
        b: scale.b,
        delta: scale.delta,
        low: scale.low,
        high: scale.high,
        clear: scale.clear,
    }
}

fn delta(change: &current_core::ShareDelta) -> output::Delta {
    output::Delta {
        a: render::share(&change.a),
        b: render::share(&change.b),
        delta: change.delta,
        low: change.low,
        high: change.high,
        clear: change.clear,
    }
}

fn pair(responses: &current_core::ResponsesPair) -> output::ResponsesPair {
    let side = |side: &Option<current_core::Responses>| side.as_ref().map(render::responses);
    output::ResponsesPair {
        a: side(&responses.a),
        b: side(&responses.b),
    }
}

/// Cuts the texts of the two setups.
fn shorten(comparison: &mut output::Comparison, most: usize) {
    for factor in &mut comparison.factors {
        factor.factor = clip(&factor.factor, most);
        for value in [&mut factor.a, &mut factor.b].into_iter().flatten() {
            *value = clip(value, most);
        }
    }
    for decision in &mut comparison.decisions {
        decision.prompt = clip(&decision.prompt, most);
        for option in &mut decision.options {
            option.option = clip(&option.option, most);
        }
    }
    for scale in &mut comparison.scales {
        scale.prompt = clip(&scale.prompt, most);
    }
    for left_out in &mut comparison.not_compared {
        left_out.prompt = clip(&left_out.prompt, most);
        left_out.message = clip(&left_out.message, REASON + most);
    }
}

/// The end of a line about a difference: what keeps it from being clear.
fn unless_clear(clear: bool, caveat: Option<Caveat>, unusable: bool) -> &'static str {
    if unusable {
        ", not to be used"
    } else if caveat == Some(Caveat::MissingAnswers) {
        ", in doubt because of people without a clear answer"
    } else if clear {
        ""
    } else {
        ", not clearly different from zero"
    }
}

fn delta_text(change: &output::Delta, caveat: Option<Caveat>, unusable: bool) -> String {
    let side = |share: &output::Share| share.share.map_or(NO_ANSWERS.to_owned(), percent);
    let (a, b) = (side(&change.a), side(&change.b));
    let (Some(delta), Some(low), Some(high)) = (change.delta, change.low, change.high) else {
        return format!("{a} to {b}, so there is no difference to show");
    };
    format!(
        "{a} to {b}, {} (95% interval {}){}",
        difference(delta * 100.0, 0, change.clear, POINTS),
        interval(low * 100.0, high * 100.0, 0, change.clear, POINTS),
        unless_clear(change.clear, caveat, unusable)
    )
}

fn scale_text(scale: &output::ScaleDelta, unusable: bool) -> String {
    let digits = scale.decimals;
    let side = |mean: Option<f64>| mean.map_or(NO_ANSWERS.to_owned(), |mean| fixed(mean, digits));
    let (a, b) = (side(scale.a), side(scale.b));
    let ends = format!("on {} to {}", scale.min, scale.max);
    let (Some(delta), Some(low), Some(high)) = (scale.delta, scale.low, scale.high) else {
        return format!("mean {a} to {b} {ends}, so there is no difference to show");
    };
    // The interval has one more decimal.
    format!(
        "mean {a} to {b} {ends}, {} (95% interval {}){}",
        difference(delta, digits, scale.clear, ""),
        interval(low, high, digits + 1, scale.clear, ""),
        unless_clear(scale.clear, scale.caveat, unusable)
    )
}

fn comparison_text(result: &output::Comparison) -> String {
    let lead = result
        .warning
        .as_ref()
        .map(|warning| format!("Warning: {warning}\n\n"))
        .unwrap_or_default();
    let unusable = result.a.unusable || result.b.unusable;
    let mut text = render::warned(&result.unusable);
    text.push_str(&format!(
        "{lead}## “{}” against “{}”\n{BASIS} Intervals cover sample size only.\n",
        line(&result.b.name),
        line(&result.a.name)
    ));
    text.push_str(&factors_text(result));
    text.push_str(&format!(
        "\n\nSupport: {}",
        delta_text(&result.support, result.caveat, unusable)
    ));
    for decision in &result.decisions {
        text.push_str(&format!("\n\n{}", line(&decision.prompt)));
        for option in &decision.options {
            text.push_str(&format!(
                "\n- {}: {}",
                line(&option.option),
                delta_text(&option.change, decision.caveat, unusable)
            ));
        }
    }
    for scale in &result.scales {
        text.push_str(&format!(
            "\n\n{}\n- {}",
            line(&scale.prompt),
            scale_text(scale, unusable)
        ));
    }
    if !result.not_compared.is_empty() {
        text.push_str("\n\nNot compared:");
        for left_out in &result.not_compared {
            text.push_str(&format!("\n- {}", line(&left_out.message)));
        }
    }
    text.push_str(&format!("\n\n{}", line(&result.note)));
    text
}

/// What was set up differently.
fn factors_text(result: &output::Comparison) -> String {
    let mut text = String::new();
    if result.factors.is_empty() {
        text.push_str("\nNo factor differs.");
    }
    for factor in &result.factors {
        let value = |v: &Option<String>| v.as_ref().map_or("not set".to_owned(), |v| line(v));
        text.push_str(&format!(
            "\n- {}: {} to {}",
            line(&factor.factor),
            value(&factor.a),
            value(&factor.b)
        ));
    }
    if !result.other_differences.is_empty() {
        text.push_str(&format!(
            "\nAlso different: {}.",
            line(&result.other_differences.join(", "))
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text agrees with `clear`, as in the app.
    #[test]
    fn a_clear_difference_reads_as_one() {
        let share = |share| output::Share {
            count: 0,
            total: 1,
            share: Some(share),
            low: None,
            high: None,
        };
        let change = |low, clear| output::Delta {
            a: share(0.2),
            b: share(0.32),
            delta: Some(0.12),
            low: Some(low),
            high: Some(0.24),
            clear,
        };
        assert_eq!(
            delta_text(&change(0.003, true), None, false),
            "20% to 32%, +12 points (95% interval +0.3 points to +24 points)"
        );
        assert_eq!(
            delta_text(&change(-0.003, false), None, false),
            "20% to 32%, +12 points (95% interval +0 points to +24 points), not clearly different from zero"
        );
        let scale = output::ScaleDelta {
            prompt: "How much?".to_owned(),
            min: 0.0,
            max: 10.0,
            decimals: 1,
            a: Some(5.0),
            b: Some(5.04),
            delta: Some(0.04),
            low: Some(0.000_01),
            high: Some(0.08),
            clear: true,
            responses: output::ResponsesPair { a: None, b: None },
            caveat: None,
        };
        assert_eq!(
            scale_text(&scale, false),
            "mean 5.0 to 5.0 on 0 to 10, +0.04 (95% interval above 0 to +0.08)"
        );
    }
}
