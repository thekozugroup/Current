//! A poll: everyone answers in private, before, after or without a discussion.

use std::collections::{BTreeMap, HashSet};

use serde_json::Value;

use super::{
    ANSWER, Run, Step, Stop,
    calls::CallError,
    parse,
    prompts::{self, Asked, Example, Scene},
    reading::{Open, gap, has_any, still_open},
    society::Society,
};
use crate::{
    error::Failure,
    metrics,
    model::{
        Action, AgentState, Answer, Emotion, Event, Issue, OpenAnswer, Phase, Post, PostKind,
        SimulationConfig, Stage,
    },
    providers::json::{Gap, Reading, Wanted},
    storage::StepRecord,
    util::new_id,
};

impl Run {
    /// Asks every agent in private.
    pub(super) async fn poll(
        &self,
        scene: &Scene<'_>,
        society: &mut Society,
        stage: Stage,
        ask_open: bool,
    ) -> Step<()> {
        let (phase, message) = match stage {
            Stage::Baseline => (Phase::Baseline, "Collecting first answers"),
            Stage::Stability => (Phase::Stability, "Asking everyone again"),
            Stage::Round | Stage::Final => (Phase::Final, "Taking the final poll"),
        };
        self.begin(phase, society.agents.len(), message)?;
        let asked: Vec<usize> = (0..society.agents.len()).collect();
        let people = &*society;
        let results = self
            .each(asked, |index| async move {
                let agent = &people.agents[index];
                let memory = (stage == Stage::Final).then(|| people.memory(index));
                let events: Vec<&Event> = if stage == Stage::Final {
                    self.config.events.iter().collect()
                } else {
                    Vec::new()
                };
                let Asked {
                    prompt,
                    example,
                    allowed,
                } = prompts::private(
                    scene,
                    (index, agent),
                    self.segment(agent),
                    self.seed,
                    &events,
                    memory.as_ref(),
                    ask_open,
                );
                let read =
                    |value: &Value, wanted| read_private(value, wanted, &self.config, &allowed);
                self.call_until_clear(prompt, self.config.temperature, ANSWER, read)
                    .await
                    .map(|answer| {
                        let copied = answer.repeats(&example);
                        (answer, copied)
                    })
            })
            .await;

        let round = if stage == Stage::Final {
            self.config.rounds
        } else {
            0
        };
        let mut record = StepRecord::default();
        let mut last_error = None;
        for (index, result) in results.into_iter().enumerate() {
            let agent_id = society.agents[index].id.clone();
            let (answer, copied_example) = match result {
                Ok(answer) => answer,
                Err(CallError::Stopped) => continue,
                Err(CallError::Failed(failure)) => {
                    last_error = Some(failure.clone());
                    record.issues.push(Issue {
                        phase,
                        round: None,
                        agent_id: Some(agent_id),
                        message: failure.message,
                        remote_text: failure.remote,
                    });
                    continue;
                }
            };
            let unclear = answer.open_points();
            let mut action = Action::Pass;
            if stage == Stage::Baseline && !answer.opinion.is_empty() {
                action = Action::Post;
                record.posts.push(Post {
                    id: new_id(),
                    seq: (society.posts.len() + record.posts.len() + 1) as u32,
                    round,
                    agent_id: agent_id.clone(),
                    kind: PostKind::Post,
                    parent_id: None,
                    content: answer.opinion.clone(),
                    theme_id: None,
                });
            }
            for (outcome_id, text) in answer.open {
                record.open_answers.push(OpenAnswer {
                    outcome_id,
                    agent_id: agent_id.clone(),
                    text,
                    group: None,
                });
            }
            record.states.push(AgentState {
                agent_id,
                stage,
                round,
                stance: answer.stance,
                sentiment: answer.sentiment,
                emotion: answer.emotion,
                confidence: answer.confidence,
                action,
                answers: answer.answers,
                reason: answer.opinion,
                kept_stance: false,
                unclear,
                copied_example,
            });
        }
        self.save(|writer| writer.step(&record)).await?;
        let opened: HashSet<&str> = (record.open_answers.iter())
            .map(|open| open.agent_id.as_str())
            .collect();
        let answered = (record.states.iter())
            .filter(|state| metrics::usable(state, opened.contains(state.agent_id.as_str())))
            .count();
        // Without a discussion the first answers are the result, so the same rule holds.
        if stage == Stage::Final
            || (stage == Stage::Baseline && self.config.rounds == 0 && !record.states.is_empty())
        {
            self.require_majority(stage, answered, society.agents.len(), last_error.as_ref())?;
        }
        let nobody = record.states.is_empty();
        if stage == Stage::Baseline {
            society.absorb(&record);
        }
        self.checkpoint()?;
        match (nobody, last_error, stage) {
            // Without first answers there is nothing to discuss or measure.
            (true, Some(error), Stage::Baseline) => Err(Stop::Failed(error)),
            _ => Ok(()),
        }
    }

    /// Ends the run when too few people answered the poll that gives the result for it to
    /// stand for the group. A user who cancels gets a cancelled run instead.
    fn require_majority(
        &self,
        stage: Stage,
        answered: usize,
        people: usize,
        error: Option<&Failure>,
    ) -> Step<()> {
        let mut live = self.live();
        if metrics::enough(answered, people) || (self.stop.is_cancelled() && live.fatal.is_none()) {
            return Ok(());
        }
        let who = match answered {
            0 => format!("None of the {people} people"),
            _ => format!("Only {answered} of {people} people"),
        };
        let what = if stage != Stage::Final && answered == 0 {
            "gave a clear answer, so there is no result."
        } else if stage == Stage::Final {
            "gave a clear answer in the final poll, so there is no final result. The numbers below come from the last round of discussion."
        } else {
            "gave a clear answer, so there is no result for the group. The numbers below stand only for those who did."
        };
        let cause = live.fatal.as_ref().or(error).cloned().unwrap_or_default();
        let reason = if cause.message.is_empty() {
            ""
        } else {
            " Reason:"
        };
        let failure = cause.after(&format!("{who} {what}{reason}"));
        live.fatal = Some(failure.clone());
        Err(Stop::Failed(failure))
    }
}

/// A private answer after reading. What could not be read is `None` or absent.
#[derive(Debug)]
struct PrivateAnswer {
    opinion: String,
    stance: Option<f64>,
    sentiment: Option<f64>,
    emotion: Option<Emotion>,
    confidence: Option<f64>,
    answers: BTreeMap<String, Answer>,
    open: Vec<(String, String)>,
    /// Points left open, and the outcome id behind each `q` key.
    unclear: Open,
    outcomes: BTreeMap<String, String>,
}

/// Reads whatever is clear, each point for itself. Fails only when nothing is.
fn read_private(
    value: &Value,
    wanted: Wanted,
    config: &SimulationConfig,
    allowed: &BTreeMap<String, String>,
) -> Result<PrivateAnswer, String> {
    let mut answer = PrivateAnswer {
        opinion: parse::text(&value["opinion"]).unwrap_or_default(),
        stance: parse::stance(&value["stance"]),
        sentiment: parse::sentiment(&value["sentiment"]),
        emotion: parse::emotion(&value["emotion"]),
        confidence: parse::confidence(&value["confidence"]),
        answers: parse::answers(value, &config.outcomes),
        open: parse::open_answers(value, &config.outcomes),
        unclear: allowed.clone(),
        outcomes: config
            .outcomes
            .iter()
            .enumerate()
            .map(|(index, outcome)| (format!("q{}", index + 1), outcome.id.clone()))
            .collect(),
    };
    let usable = match wanted {
        Wanted::All => {
            !answer.opinion.is_empty()
                || !answer.answers.is_empty()
                || !answer.open.is_empty()
                || answer.stance.is_some()
                || answer.sentiment.is_some()
                || answer.emotion.is_some()
                || answer.confidence.is_some()
        }
        Wanted::Open => has_any(value, allowed),
    };
    if !usable {
        return Err("the keys \"opinion\" and \"stance\" are missing".to_owned());
    }
    for (key, clear) in [
        ("stance", answer.stance.is_some()),
        ("sentiment", answer.sentiment.is_some()),
        ("emotion", answer.emotion.is_some()),
        ("confidence", answer.confidence.is_some()),
    ] {
        if clear {
            answer.unclear.remove(key);
        }
    }
    for (key, outcome) in &answer.outcomes {
        if answer.answers.contains_key(outcome) {
            answer.unclear.remove(key);
        }
    }
    Ok(answer)
}

impl PrivateAnswer {
    /// Names of the points that stayed open, with outcomes by id.
    fn open_points(&self) -> Vec<String> {
        self.unclear
            .keys()
            .map(|key| self.outcomes.get(key).unwrap_or(key).clone())
            .collect()
    }

    /// Whether this is the example from the prompt, sent back.
    fn repeats(&self, example: &Example) -> bool {
        self.opinion == example.text
            || (self.stance == Some(example.stance)
                && self.sentiment == Some(example.sentiment)
                && self.emotion == example.emotion
                && self.confidence == example.confidence
                && self.answers == example.answers)
    }
}

impl Reading for PrivateAnswer {
    fn unclear(&self) -> Option<Gap> {
        gap(&self.unclear)
    }

    fn join(mut self, second: Self) -> Self {
        self.unclear = still_open(self.unclear, &second.unclear);
        if self.opinion.is_empty() {
            self.opinion = second.opinion;
        }
        self.stance = self.stance.or(second.stance);
        self.sentiment = self.sentiment.or(second.sentiment);
        self.emotion = self.emotion.or(second.emotion);
        self.confidence = self.confidence.or(second.confidence);
        for (outcome, answer) in second.answers {
            self.answers.entry(outcome).or_insert(answer);
        }
        for (outcome, text) in second.open {
            if !self.open.iter().any(|(known, _)| *known == outcome) {
                self.open.push((outcome, text));
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{super::reading::tests::allowed, *};
    use serde_json::json;

    #[test]
    fn a_second_answer_fills_gaps_and_changes_nothing_else() {
        let config = SimulationConfig {
            outcomes: ["a", "b"]
                .map(|id| crate::model::Outcome {
                    id: id.into(),
                    options: vec!["Yes".into(), "No".into()],
                    ..Default::default()
                })
                .to_vec(),
            ..SimulationConfig::default()
        };
        let keys = allowed(&["stance", "sentiment", "emotion", "confidence", "q1", "q2"]);
        let read = |value: &Value, wanted| read_private(value, wanted, &config, &keys);
        let first = read(
            &json!({"opinion": "One.", "stance": "oppose", "sentiment": "positive", "q1": "Yes",
                    "emotion": "purple", "confidence": "?", "q2": "It depends"}),
            Wanted::All,
        )
        .unwrap();
        assert_eq!(
            Reading::unclear(&first).unwrap().keys,
            ["confidence", "emotion", "q2"]
        );
        let second = read(
            &json!({"opinion": "Two.", "stance": "strongly support", "sentiment": "negative",
                    "q1": "No", "emotion": "angry", "q2": "No"}),
            Wanted::Open,
        )
        .unwrap();
        let joined = first.join(second);
        assert_eq!(joined.opinion, "One.");
        assert_eq!((joined.stance, joined.sentiment), (Some(-0.67), Some(0.5)));
        assert_eq!(joined.emotion, Some(Emotion::Angry));
        assert_eq!(joined.answers["a"], Answer::Choice("Yes".into()));
        assert_eq!(joined.answers["b"], Answer::Choice("No".into()));
        assert_eq!(joined.open_points(), ["confidence"]);
        // The second question names single keys, so one of them alone is an answer.
        assert!(read(&json!({"q2": "No"}), Wanted::Open).is_ok());
        assert!(read(&json!({"confidence": "high"}), Wanted::Open).is_ok());
        // What is clear counts, however little it is.
        assert!(read(&json!({"confidence": "high"}), Wanted::All).is_ok());
        assert!(read(&json!({"stance": "it depends"}), Wanted::All).is_err());
        assert!(read(&json!({"opinion": "Three."}), Wanted::Open).is_err());
    }
}
