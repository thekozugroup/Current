//! The second step: the model writes the people, and they get to know each other.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::{
    Run, Step, Stop,
    calls::CallError,
    network,
    population::{self, BATCH, Skeleton},
    prompts::{self, Scene},
};
use crate::{
    error::Failure,
    model::{Agent, Issue, Phase},
    storage::StepRecord,
};

impl Run {
    pub(super) async fn populate(&self, scene: &Scene<'_>) -> Step<(Vec<Agent>, Vec<Issue>)> {
        let skeletons = population::skeletons(&self.config, self.seed);
        let batch = |people: Vec<(usize, Skeleton)>| -> Vec<Vec<(usize, Skeleton)>> {
            people
                .chunk_by(|a, b| a.1.segment == b.1.segment)
                .flat_map(|segment| segment.chunks(BATCH))
                .map(<[_]>::to_vec)
                .collect()
        };
        let mut open: Vec<(usize, Skeleton)> = skeletons.into_iter().enumerate().collect();
        let mut done = Vec::new();
        let mut last_error = Failure::default();
        // The second pass asks again for people the first one left out.
        for pass in 0..2 {
            let batches = batch(std::mem::take(&mut open));
            if batches.is_empty() {
                break;
            }
            let message = if pass == 0 {
                "Creating the people"
            } else {
                "Creating the remaining people"
            };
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
            for (people, result) in results {
                match result {
                    Ok(sketches) => {
                        for (person, sketch) in people.into_iter().zip(sketches) {
                            match sketch {
                                Some(sketch) => done.push((person, sketch)),
                                None => open.push(person),
                            }
                        }
                    }
                    Err(CallError::Stopped) => return Err(Stop::Cancelled),
                    Err(CallError::Failed(failure)) => {
                        last_error = failure;
                        open.extend(people);
                    }
                }
            }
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
        let issues = if open.is_empty() {
            Vec::new()
        } else {
            let failure = last_error.after(&format!(
                "{} of {} people could not be written.",
                open.len(),
                self.config.population.size
            ));
            vec![Issue {
                phase: Phase::Population,
                round: None,
                agent_id: None,
                message: failure.message,
                remote_text: failure.remote,
            }]
        };
        Ok((agents, issues))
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
