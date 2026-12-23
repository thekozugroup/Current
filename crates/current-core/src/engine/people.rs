//! The second step: the model writes the people, and they get to know each other.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::{
    Run, Step, Stop,
    calls::CallError,
    network,
    population::{self, BATCH, Skeleton, Sketch},
    prompts::{self, Scene},
};
use crate::{
    error::Failure,
    model::{Agent, Issue, Phase},
    storage::StepRecord,
};

/// Someone to be written, with their place among all people.
type Person = (usize, Skeleton);

/// What came of asking for people.
#[derive(Default)]
struct Written {
    done: Vec<(Person, Sketch)>,
    /// Those that a reply left out, or whose call failed.
    open: Vec<Person>,
    last_error: Option<Failure>,
}

impl Run {
    /// Has the model write the people. Those it leaves out are asked for once more.
    pub(super) async fn populate(&self, scene: &Scene<'_>) -> Step<(Vec<Agent>, Vec<Issue>)> {
        let skeletons = population::skeletons(&self.config, self.seed);
        let mut open: Vec<Person> = skeletons.into_iter().enumerate().collect();
        let mut done = Vec::new();
        let mut last_error = Failure::default();
        for message in ["Creating the people", "Creating the remaining people"] {
            if open.is_empty() {
                break;
            }
            let written = self.write_people(scene, open, message).await?;
            done.extend(written.done);
            open = written.open;
            last_error = written.last_error.unwrap_or(last_error);
        }
        if done.len() < 2 {
            return Err(Stop::Failed(
                last_error.after("The model could not create the people."),
            ));
        }
        done.sort_by_key(|((index, _), _)| *index);
        let people = done
            .into_iter()
            .map(|((_, skeleton), sketch)| (skeleton, sketch))
            .collect();
        let agents = population::assemble(people, &self.config.population.segments, self.seed);
        let issues = self.missing(open.len(), last_error).into_iter().collect();
        Ok((agents, issues))
    }

    /// Asks for each of these people once, a batch of one segment at a time.
    async fn write_people(
        &self,
        scene: &Scene<'_>,
        people: Vec<Person>,
        message: &str,
    ) -> Step<Written> {
        let batches: Vec<Vec<Person>> = people
            .chunk_by(|a, b| a.1.segment == b.1.segment)
            .flat_map(|segment| segment.chunks(BATCH))
            .map(<[_]>::to_vec)
            .collect();
        self.begin(Phase::Population, batches.len(), message)?;
        let results = self
            .each(batches, |people| async move {
                let prompt = prompts::population(scene, &people);
                let size = people.len();
                let read = |value: &Value| population::read_batch(value, size);
                let tokens = 800 + 250 * size as u32;
                let result = self
                    .call(prompt, self.config.temperature, tokens.max(2048), read)
                    .await;
                (people, result)
            })
            .await;
        let mut written = Written::default();
        for (people, result) in results {
            match result {
                Ok(sketches) => {
                    for (person, sketch) in people.into_iter().zip(sketches) {
                        match sketch {
                            Some(sketch) => written.done.push((person, sketch)),
                            None => written.open.push(person),
                        }
                    }
                }
                Err(CallError::Stopped) => return Err(Stop::Cancelled),
                Err(CallError::Failed(failure)) => {
                    written.last_error = Some(failure);
                    written.open.extend(people);
                }
            }
        }
        Ok(written)
    }

    /// What to say about people who could not be written.
    fn missing(&self, count: usize, reason: Failure) -> Option<Issue> {
        let failure = reason.after(&format!(
            "{count} of {} people could not be written.",
            self.config.population.size
        ));
        (count > 0).then_some(Issue {
            phase: Phase::Population,
            round: None,
            agent_id: None,
            message: failure.message,
            remote_text: failure.remote,
        })
    }

    /// Stores the people together with who follows whom, so the graph never shows one
    /// without the other.
    pub(super) async fn connect(
        &self,
        agents: &[Agent],
        issues: Vec<Issue>,
    ) -> Step<HashMap<String, HashSet<String>>> {
        let follows = network::follow_network(agents, self.seed);
        let mut by_follower: HashMap<String, HashSet<String>> = HashMap::new();
        for link in &follows {
            by_follower
                .entry(link.follower_id.clone())
                .or_default()
                .insert(link.followee_id.clone());
        }
        let record = StepRecord {
            agents: agents.to_vec(),
            follows,
            issues,
            ..StepRecord::default()
        };
        self.save(|writer| writer.step(&record)).await?;
        Ok(by_follower)
    }
}
