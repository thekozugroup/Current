//! What is said before any number: what the results are, and when none of them may be used.

use current_core::Results;

use super::line;

/// Said with every result summary.
pub(crate) const BASIS: &str = "Simulated reactions from model-written personas, not a forecast.";

/// Reasons why no number of these results must be used.
pub(crate) fn unusable(results: &Results) -> Vec<String> {
    let warnings = results.reliability.warnings.iter();
    warnings
        .filter(|warning| warning.unusable)
        .map(|warning| warning.message.clone())
        .collect()
}

/// Warnings that stand above everything else.
pub(crate) fn warned(warnings: &[String]) -> String {
    match warnings {
        [] => String::new(),
        _ => format!("Warning: {}\n\n", line(&warnings.join(" "))),
    }
}
