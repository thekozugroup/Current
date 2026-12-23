//! The first step: the statement that people take a position on, and the summary they read.

use serde_json::Value;

use super::{ANSWER, Run, STEADY, Step, calls::CallError, parse, prompts};
use crate::{
    matching,
    model::Phase,
    providers::json::{Gap, Reading, Wanted},
    util::{clip, one_line, quoted_last},
};

impl Run {
    pub(super) async fn prepare(&self) -> Step<(String, String)> {
        self.begin(Phase::Preparing, 1, "Preparing the scenario")?;
        let own = one_line(&self.config.proposition);
        let mentions = |statement: &str| {
            self.config
                .factors
                .iter()
                .find(|factor| matching::mentions_value(statement, &factor.value))
                .map(|factor| one_line(&factor.value))
        };
        let read = |value: &Value, _: Wanted| {
            let text = |key: &str| {
                parse::text(&value[key]).ok_or_else(|| format!("the key \"{key}\" is missing"))
            };
            let brief = clip(&text("brief")?, 1200);
            if !own.is_empty() {
                return Ok(Scenario {
                    proposition: own.clone(),
                    brief,
                    value: None,
                });
            }
            let proposition = clip(&one_line(&text("proposition")?), 240);
            Ok(Scenario {
                value: mentions(&proposition),
                proposition,
                brief,
            })
        };
        let prompt = prompts::prepare(&self.config);
        let written = self.call_until_clear(prompt, STEADY, ANSWER, read).await;
        self.tick();
        let Scenario {
            proposition,
            brief,
            value,
        } = match written {
            Ok(scenario) => scenario,
            // With a statement of their own, the user's words are enough to go on.
            Err(CallError::Failed(failure)) if !own.is_empty() => {
                self.note(
                    Phase::Preparing,
                    failure.after(
                        "The summary could not be written, so everyone read your own text instead.",
                    ),
                )
                .await?;
                let background = [&self.config.context, &self.config.question]
                    .into_iter()
                    .find(|text| !text.trim().is_empty())
                    .map_or("", String::as_str);
                Scenario {
                    proposition: own,
                    brief: clip(background, 1200),
                    value: None,
                }
            }
            Err(error) => return Err(error.into_stop()),
        };
        if let Some(value) = value {
            self.note(
                Phase::Preparing,
                format!("The statement contains the value of a factor: {} Write your own statement before you compare runs with other values.", quoted_last(&clip(&value, 80))).into(),
            )
            .await?;
        }
        self.save(|writer| writer.brief(&proposition, &brief))
            .await?;
        Ok((proposition, brief))
    }
}

/// The scenario in words.
struct Scenario {
    proposition: String,
    brief: String,
    /// A factor's value that the statement states, although it should not.
    value: Option<String>,
}

impl Reading for Scenario {
    fn unclear(&self) -> Option<Gap> {
        self.value.as_ref().map(|value| Gap {
            reason: format!(
                "the proposition states a value from the facts ({}). Say it in words instead, such as \"the proposed fee\"",
                clip(value, 80)
            ),
            keys: Vec::new(),
        })
    }

    fn join(self, second: Self) -> Self {
        second
    }
}
