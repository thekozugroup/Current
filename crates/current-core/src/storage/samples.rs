//! The bundled example: a finished run that comes with the app.

use rusqlite::params;

use super::{
    NewSimulation, NewSpace, RunData, StepRecord, Store, found,
    rows::json,
    simulations::{find_sample, insert_simulation},
    spaces::insert_space,
    steps::{insert_step, insert_themes},
};
use crate::{
    error::ApiError,
    metrics::Headline,
    model::{Phase, Progress, Simulation},
    statement::Origin,
};

/// Fields of an imported run that live on the simulation itself.
#[derive(Debug, Clone)]
pub(crate) struct ImportMeta<'a> {
    pub headline: &'a Headline,
    pub proposition: &'a str,
    pub brief: &'a str,
    pub provider_name: &'a str,
    pub model: &'a str,
    pub started_at: &'a str,
    pub finished_at: &'a str,
}

impl Store {
    /// Adds a finished example in a space of its own, or finds the one that is there.
    /// One transaction, so asking twice at the same time still makes one.
    pub(crate) fn import_sample(
        &self,
        space: &NewSpace<'_>,
        id: &str,
        name: &str,
        data: &RunData,
        meta: &ImportMeta<'_>,
    ) -> Result<Option<Simulation>, ApiError> {
        self.write(|t| {
            if let Some(sample) = find_sample(t)? {
                return Ok(Some(sample));
            }
            insert_space(t, space)?;
            let new = NewSimulation {
                id,
                space_id: space.id,
                name,
                config: &data.config,
                origin: &Origin::of(&data.config, false),
                copied_from: None,
            };
            insert_simulation(t, &new)?;
            insert_themes(t, id, &data.themes)?;
            insert_step(
                t,
                id,
                &StepRecord {
                    agents: data.agents.clone(),
                    follows: data.follows.clone(),
                    states: data.states.clone(),
                    posts: data.posts.clone(),
                    reactions: data.reactions.clone(),
                    open_answers: data.open_answers.clone(),
                    issues: data.issues.clone(),
                },
            )?;
            let progress = Progress {
                phase: Phase::Done,
                round: data.config.rounds,
                total_rounds: data.config.rounds,
                fraction: 1.0,
                message: "Done".to_owned(),
                ..Progress::default()
            };
            let changed = t.execute(
                "UPDATE simulations SET status = 'completed', sample = 1, progress = ?2, usage = ?3,
                    headline = ?4, report = ?5, proposition = ?6, brief = ?7, provider_name = ?8,
                    model = ?9, started_at = ?10, finished_at = ?11, updated_at = ?11 WHERE id = ?1",
                params![
                    id,
                    json(&progress)?,
                    json(&data.usage)?,
                    json(meta.headline)?,
                    json(&data.report)?,
                    meta.proposition,
                    meta.brief,
                    meta.provider_name,
                    meta.model,
                    meta.started_at,
                    meta.finished_at,
                ],
            )?;
            found(changed, "simulation")?;
            Ok(None)
        })
    }
}
