//! What a run found: its results, people and posts, the comparison of two and the files to
//! save.

use std::sync::{Arc, PoisonError};

use super::Core;
use crate::{
    api::{
        types::{
            AgentDetail, ExportFormat, ExportedFile, Graph, GraphRequest, PostList, PostsRequest,
        },
        views,
    },
    error::ApiError,
    layout,
    metrics::{self, Comparison, Results},
    model::{Agent, Simulation, SimulationStatus, Theme},
    report::export,
    storage::RunData,
};

/// Graph positions, and the first agent of the run they belong to: a simulation that ran
/// again has other people.
#[derive(Clone)]
pub(super) struct Layout {
    first_agent: String,
    points: Arc<Vec<(f64, f64)>>,
}

/// Simulations whose graph positions are kept in memory.
const KEPT_LAYOUTS: usize = 32;

impl Core {
    /// Every metric and the written report. `None` until the first answers are in.
    pub fn results(&self, id: &str) -> Result<Option<Results>, ApiError> {
        let simulation = self.simulation(id)?;
        let data = self.store.run_data(id)?;
        Ok(metrics::compute(id, simulation.status, &data))
    }

    /// Agents, follow links and everyone's state at each point of the run.
    pub fn graph(&self, id: &str) -> Result<Graph, ApiError> {
        let simulation = self.simulation(id)?;
        let data = self.store.run_data(id)?;
        let results = metrics::compute(id, simulation.status, &data);
        let layout = self.layout(&simulation, &data);
        Ok(views::graph(&simulation, data, results.as_ref(), &layout))
    }

    /// The graph, or only its newest frames when the request says which ones the caller has.
    pub fn graph_after(&self, request: &GraphRequest) -> Result<Graph, ApiError> {
        let held = request.after.unwrap_or(0);
        if held > 0 {
            let simulation = self.simulation(&request.id)?;
            let data = self.store.newest_frames(&simulation.id, held)?;
            let results = metrics::compute(&simulation.id, simulation.status, &data);
            let graph = views::newer_frames(&simulation.id, &data, results.as_ref(), held);
            if request.run.as_ref() == Some(&graph.run) && held <= graph.frame_count {
                return Ok(graph);
            }
        }
        self.graph(&request.id)
    }

    /// Where the agents are drawn. Computed once for each run and process.
    fn layout(&self, simulation: &Simulation, data: &RunData) -> Arc<Vec<(f64, f64)>> {
        let first_agent = data.agents.first().map_or("", |agent| agent.id.as_str());
        let layouts = || self.layouts.lock().unwrap_or_else(PoisonError::into_inner);
        let known = layouts()
            .iter()
            .find(|(id, layout)| *id == simulation.id && layout.first_agent == first_agent)
            .map(|(_, layout)| Arc::clone(&layout.points));
        if let Some(points) = known {
            return points;
        }
        let seed = simulation.config.seed.unwrap_or_default();
        let points = Arc::new(layout::layout(&data.agents, &data.follows, u64::from(seed)));
        let mut layouts = layouts();
        layouts.retain(|(id, _)| *id != simulation.id);
        if layouts.len() >= KEPT_LAYOUTS {
            layouts.remove(0);
        }
        layouts.push((
            simulation.id.clone(),
            Layout {
                first_agent: first_agent.to_owned(),
                points: Arc::clone(&points),
            },
        ));
        points
    }

    /// Posts, filtered.
    pub fn posts(&self, request: &PostsRequest) -> Result<PostList, ApiError> {
        self.store.posts(request)
    }

    /// Posts, filtered by what `find` makes of the people and themes of the run, for a caller
    /// who knows them by name only. Computes no metrics. The run is the one with `id`, whatever
    /// the request says. Returns the themes as well, to name them.
    pub fn read_posts<E: From<ApiError>>(
        &self,
        id: &str,
        find: impl FnOnce(&[Agent], &[Theme]) -> Result<PostsRequest, E>,
    ) -> Result<(PostList, Vec<Theme>), E> {
        self.store.posts_found(id, find)
    }

    /// One agent with their views over time, posts and connections.
    pub fn agent(&self, id: &str, agent_id: &str) -> Result<AgentDetail, ApiError> {
        self.store.agent(id, agent_id)
    }

    /// Differences between two simulations, `b - a`.
    pub fn compare(&self, a: &str, b: &str) -> Result<Comparison, ApiError> {
        let [a, b] = self.comparable(a, b)?;
        Ok(metrics::compare((&a.0, &a.1), (&b.0, &b.1)))
    }

    /// Two simulations with their results, if they can be compared: two different ones, each
    /// over and with answers. The error names the one that cannot as the field `a` or `b`.
    pub fn comparable(&self, a: &str, b: &str) -> Result<[(Simulation, Results); 2], ApiError> {
        if a == b {
            return Err(ApiError::invalid_field(
                "b",
                "Choose two different simulations.",
            ));
        }
        Ok([self.finished(a, "a")?, self.finished(b, "b")?])
    }

    fn finished(&self, id: &str, field: &str) -> Result<(Simulation, Results), ApiError> {
        let simulation = self.simulation(id)?;
        let results = match simulation.status {
            SimulationStatus::Running => None,
            _ => self.results(id)?,
        };
        let results = results.ok_or_else(|| {
            let message = format!("“{}” has no finished results to compare.", simulation.name);
            ApiError::invalid_field(field, message)
        })?;
        Ok((simulation, results))
    }

    /// A Markdown report or a JSON file.
    pub fn export(&self, id: &str, format: ExportFormat) -> Result<ExportedFile, ApiError> {
        let simulation = self.simulation(id)?;
        let data = self.store.run_data(id)?;
        let results = metrics::compute(id, simulation.status, &data);
        Ok(match format {
            ExportFormat::Markdown => {
                let results = results.ok_or_else(|| {
                    ApiError::conflict(
                        "There are no results to export yet. Run the simulation first.",
                    )
                })?;
                ExportedFile {
                    file_name: export::file_name(&simulation, "md"),
                    media_type: "text/markdown".to_owned(),
                    content: export::markdown(&simulation, &results),
                }
            }
            ExportFormat::Json => ExportedFile {
                file_name: export::file_name(&simulation, "json"),
                media_type: "application/json".to_owned(),
                content: export::json(&simulation, results.as_ref(), &data)?,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::CoreOptions;
    use std::sync::atomic::Ordering;

    #[test]
    fn posts_are_found_by_name_without_loading_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
        let id = core.load_sample().unwrap().simulation_id;
        let all = core.store.run_data(&id).unwrap();
        let author = all.posts[0].agent_id.clone();
        let author = all.agents.iter().find(|agent| agent.id == author).unwrap();
        let before = core.store.loads.load(Ordering::Relaxed);
        let (found, themes) = core
            .read_posts::<ApiError>(&id, |agents, themes| {
                assert_eq!(themes, all.themes);
                let agent = agents.iter().find(|agent| agent.name == author.name);
                Ok(PostsRequest {
                    agent_id: agent.map(|agent| agent.id.clone()),
                    ..PostsRequest::default()
                })
            })
            .unwrap();
        assert_eq!(core.store.loads.load(Ordering::Relaxed), before);
        assert_eq!(themes, all.themes);
        assert!(!found.posts.is_empty() && found.posts.len() < all.posts.len());
        assert!(
            found
                .posts
                .iter()
                .all(|post| post.agent_name == author.name)
        );
        // An error of the caller comes back as it is.
        let refused = core.read_posts(&id, |_, _| Err(ApiError::not_found("theme")));
        assert_eq!(refused.unwrap_err(), ApiError::not_found("theme"));
    }
}
