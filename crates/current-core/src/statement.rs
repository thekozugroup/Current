//! Keeping a statement and the factors it was written for in step.
//!
//! Stance is measured against one sentence. When that sentence says "$55" and the factor
//! is later set to $90, agents are told one price and asked about another.

use serde::{Deserialize, Serialize};

use crate::{
    matching,
    model::{Factor, SimulationConfig},
    util::one_line,
};

/// A factor's value at the time a statement was set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct KnownFactor {
    pub id: String,
    pub name: String,
    pub value: String,
}

/// Where the statement in a setup comes from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Origin {
    /// Written by a model in the run this setup was copied from.
    pub generated: bool,
    /// The factors as they were then.
    pub factors: Vec<KnownFactor>,
    /// The question as it was then.
    pub question: String,
}

impl Origin {
    /// The statement was set together with this setup.
    pub(crate) fn of(config: &SimulationConfig, generated: bool) -> Self {
        Self {
            generated: generated && !config.proposition.is_empty(),
            factors: config
                .factors
                .iter()
                .map(|factor| KnownFactor {
                    id: factor.id.clone(),
                    name: factor.name.clone(),
                    value: factor.value.clone(),
                })
                .collect(),
            question: config.question.clone(),
        }
    }

    /// Whether the statement was set for another question than the one asked now.
    pub(crate) fn asks_something_else(&self, question: &str) -> bool {
        one_line(&self.question) != one_line(question)
    }

    /// Factors whose old value the statement states, although it is another one now.
    pub(crate) fn outdated(&self, statement: &str, factors: &[Factor]) -> Vec<&KnownFactor> {
        self.factors
            .iter()
            .filter(|known| {
                let now = factors
                    .iter()
                    .find(|factor| factor.id == known.id)
                    .or_else(|| {
                        factors
                            .iter()
                            .find(|factor| one_line(&factor.name) == one_line(&known.name))
                    })
                    .map(|factor| factor.value.as_str());
                matching::outdated_value(statement, &known.value, now)
            })
            .collect()
    }
}

/// Settles the statement of a setup that replaces another one, and says where it comes
/// from now. Words a person wrote always stay. The estimate warns when they may no longer
/// fit.
pub(crate) fn carry_over(
    before: &SimulationConfig,
    origin: &Origin,
    after: &mut SimulationConfig,
) -> Origin {
    if after.proposition != before.proposition {
        return Origin::of(after, false);
    }
    // A generated statement carried over from another question would measure the wrong
    // thing, and nobody would notice.
    let stale = origin.generated
        && (one_line(&after.question) != one_line(&before.question)
            || !origin
                .outdated(&after.proposition, &after.factors)
                .is_empty());
    if stale {
        after.proposition.clear();
        return Origin::of(after, false);
    }
    origin.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(statement: &str, value: &str) -> SimulationConfig {
        SimulationConfig {
            question: "Q".into(),
            proposition: statement.into(),
            factors: vec![Factor {
                id: "f".into(),
                name: "Price".into(),
                value: value.into(),
                note: None,
            }],
            ..SimulationConfig::default()
        }
    }

    #[test]
    fn a_changed_value_clears_only_a_generated_statement_that_states_it() {
        for (statement, generated, value, kept) in [
            ("The cafe should charge 4.50.", true, "$9.00", false),
            ("The cafe should charge 4.50.", false, "$9.00", true),
            ("The cafe should charge 4.50.", true, "4.50", true),
            ("The cafe should raise its price.", true, "$9.00", true),
        ] {
            let before = config(statement, "$4.50");
            let origin = Origin::of(&before, generated);
            let mut after = config(statement, value);
            let now = carry_over(&before, &origin, &mut after);
            assert_eq!(!after.proposition.is_empty(), kept, "{statement} {value}");
            assert_eq!(now.generated, generated && kept);
        }
    }

    #[test]
    fn a_new_statement_belongs_to_the_user_and_the_new_values() {
        let before = config("Charge 4.50.", "$4.50");
        let origin = Origin::of(&before, true);
        let mut after = config("Charge 9.", "$9");
        let now = carry_over(&before, &origin, &mut after);
        assert_eq!(after.proposition, "Charge 9.");
        assert_eq!(
            (now.generated, now.factors[0].value.as_str()),
            (false, "$9")
        );
    }

    #[test]
    fn a_new_question_or_a_removed_factor_counts_too() {
        let before = config("Charge 4.50.", "$4.50");
        let mut after = before.clone();
        after.question = "Other".into();
        let kept = carry_over(&before, &Origin::of(&before, false), &mut after);
        assert_eq!(after.proposition, "Charge 4.50.", "a person wrote this");
        assert!(kept.asks_something_else("Other") && !kept.asks_something_else(" Q "));
        carry_over(&before, &Origin::of(&before, true), &mut after);
        assert!(after.proposition.is_empty());
        // Other line breaks do not make it another question.
        let mut after = before.clone();
        after.question = " Q\n".into();
        carry_over(&before, &Origin::of(&before, true), &mut after);
        assert_eq!(after.proposition, "Charge 4.50.");

        let origin = Origin::of(&before, false);
        assert_eq!(origin.outdated("Charge 4.50.", &[]).len(), 1);
        // The factor was replaced by one of the same name.
        let mut same = before.factors.clone();
        same[0].id = "g".into();
        assert!(origin.outdated("Charge 4.50.", &same).is_empty());
    }
}
