//! What an agent has to know about a setup before a run: the problems that keep it from
//! running, and the warnings that do not.

use current_core::Estimate;

use crate::{error::tool_field, output, render::line};

/// What would keep a setup from running, by argument name.
pub(super) fn problems(estimate: &Estimate) -> Vec<output::Problem> {
    let problems = estimate.problems.iter();
    problems
        .map(|problem| output::Problem {
            argument: tool_field(&problem.field),
            message: problem.message.clone(),
        })
        .collect()
}

pub(super) fn problem_lines(problems: &[output::Problem]) -> String {
    problems
        .iter()
        .map(|problem| format!("\n- `{}`: {}", problem.argument, problem.message))
        .collect()
}

pub(super) fn warning_lines(warnings: &[String]) -> String {
    warnings
        .iter()
        .map(|warning| format!("\nWarning: {}", line(warning)))
        .collect()
}
