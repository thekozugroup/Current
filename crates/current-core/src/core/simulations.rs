//! Simulations and their setups: making, changing, copying and deleting them.

use std::collections::HashSet;

use super::Core;
use crate::{
    api::{
        types::{
            Deleted, SimulationCreate, SimulationDuplicate, SimulationMade, SimulationSummary,
            SimulationUpdate,
        },
        validate, views,
    },
    error::ApiError,
    limits,
    model::Simulation,
    statement::Origin,
    storage::{NewSimulation, SimulationPageRequest, Wait},
    util::new_id,
};

/// A part of the list of simulations.
#[derive(Debug, Clone)]
pub struct SimulationPage {
    /// Newest first.
    pub simulations: Vec<SimulationSummary>,
    /// How many match, over all pages.
    pub total: u32,
    /// How many there are of any status.
    pub any_status: u32,
}

impl Core {
    /// One page of what [`Core::simulations`] returns. Takes as long as the page is, not as
    /// the list is.
    pub fn simulation_page(
        &self,
        request: &SimulationPageRequest<'_>,
    ) -> Result<SimulationPage, ApiError> {
        self.sweep(Wait::Never)?;
        if let Some(id) = request.space_id {
            self.store.space(id)?;
        }
        let page = self.store.simulation_page(request)?;
        Ok(SimulationPage {
            simulations: page.simulations.into_iter().map(views::summary).collect(),
            total: page.total,
            any_status: page.any_status,
        })
    }

    /// Simulations of one space or of all, newest first.
    pub fn simulations(&self, space_id: Option<&str>) -> Result<Vec<SimulationSummary>, ApiError> {
        self.sweep(Wait::Never)?;
        if let Some(id) = space_id {
            self.store.space(id)?;
        }
        let simulations = self.store.simulations(space_id)?;
        Ok(simulations.into_iter().map(views::summary).collect())
    }

    /// One simulation with its setup.
    pub fn simulation(&self, id: &str) -> Result<Simulation, ApiError> {
        self.sweep(Wait::Never)?;
        self.store.simulation(id)
    }

    /// The simulation created with an external key, if there is one.
    pub fn simulation_by_key(&self, external_key: &str) -> Result<Option<Simulation>, ApiError> {
        self.sweep(Wait::Never)?;
        self.store
            .simulation_id_by_key(external_key.trim())?
            .map(|id| self.store.simulation(&id))
            .transpose()
    }

    /// Creates a draft. With an external key that is taken, returns the simulation that
    /// has it and creates nothing.
    pub fn create_simulation(&self, request: SimulationCreate) -> Result<Simulation, ApiError> {
        Ok(self.find_or_create_simulation(request)?.simulation)
    }

    /// Like [`Core::create_simulation`], and says whether the simulation is new. Of several
    /// callers with the same external key at the same time, also in other processes, one
    /// creates it. Without a key it is always new.
    pub fn find_or_create_simulation(
        &self,
        request: SimulationCreate,
    ) -> Result<SimulationMade, ApiError> {
        let name = validate::name(&request.name, "name", limits::SIMULATION_NAME)?;
        let key = validate::external_key(request.external_key.as_deref())?;
        let mut config = request.config.unwrap_or_default();
        validate::normalize(&mut config);
        validate::config(&config, false)?;
        let new = NewSimulation {
            id: &new_id(),
            space_id: &request.space_id,
            name: &name,
            config: &config,
            origin: &Origin::of(&config, false),
            copied_from: None,
        };
        self.make(key, &new)
    }

    /// Adds a draft. With an external key that is taken, finds the simulation that has it.
    fn make(&self, key: Option<&str>, new: &NewSimulation<'_>) -> Result<SimulationMade, ApiError> {
        let (id, created) = self.store.insert_draft(key, new)?;
        Ok(SimulationMade {
            simulation: self.simulation(&id)?,
            created,
        })
    }

    /// Renames, moves or changes the setup of a simulation. A failed or cancelled one
    /// goes back to a draft without results when its setup changes. With an expected
    /// revision, nothing is written when somebody else changed it first.
    pub fn update_simulation(&self, request: SimulationUpdate) -> Result<Simulation, ApiError> {
        self.sweep(Wait::Never)?;
        let name = request
            .name
            .map(|name| validate::name(&name, "name", limits::SIMULATION_NAME))
            .transpose()?;
        let config = match request.config {
            None => None,
            Some(mut config) => {
                validate::normalize(&mut config);
                validate::config(&config, false)?;
                Some(config)
            }
        };
        self.store.update_simulation(
            &request.id,
            name.as_deref(),
            request.space_id.as_deref(),
            config,
            request.expected_revision,
        )
    }

    /// Copies a setup into a new draft. The copy keeps the statement and the seed, so a
    /// change in one factor is the only difference between the two runs. A statement
    /// written by a model is dropped later, when a value it states changes.
    ///
    /// With an external key that is taken, returns the simulation that has it and copies
    /// nothing.
    pub fn duplicate_simulation(
        &self,
        request: SimulationDuplicate,
    ) -> Result<Simulation, ApiError> {
        Ok(self.find_or_duplicate_simulation(request)?.simulation)
    }

    /// Like [`Core::duplicate_simulation`], and says whether the copy is new.
    pub fn find_or_duplicate_simulation(
        &self,
        request: SimulationDuplicate,
    ) -> Result<SimulationMade, ApiError> {
        let key = validate::external_key(request.external_key.as_deref())?;
        // Asked again, the original may have changed or be gone. The copy is what counts.
        if let Some(key) = key
            && let Some(simulation) = self.simulation_by_key(key)?
        {
            return Ok(SimulationMade {
                simulation,
                created: false,
            });
        }
        let original = self.simulation(&request.id)?;
        let mut origin = self.store.statement_origin(&request.id)?;
        let mut config = original.config;
        validate::normalize(&mut config);
        validate::config(&config, false)?;
        if config.proposition.is_empty() {
            config.proposition = original.proposition;
            origin = Origin::of(&config, true);
        }
        let name = match request.name {
            Some(name) => validate::name(&name, "name", limits::SIMULATION_NAME)?,
            None => copy_name(&original.name, &self.store.simulation_names()?),
        };
        let space_id = request.space_id.unwrap_or(original.space_id);
        let new = NewSimulation {
            id: &new_id(),
            space_id: &space_id,
            name: &name,
            config: &config,
            origin: &origin,
            copied_from: Some(&request.id),
        };
        self.make(key, &new)
    }

    /// Deletes a simulation. Stops it first when it is running.
    pub fn delete_simulation(&self, id: &str) -> Result<Deleted, ApiError> {
        self.store.delete_simulation(id)?;
        self.stop_runs(id);
        self.give_space_back();
        Ok(Deleted { id: id.to_owned() })
    }

    /// Takes back a draft that the caller has just made, given as it was returned. Deletes
    /// it, in one step, only if it is still a draft with that revision in that space, so it
    /// was not renamed, changed, moved or started, and if no other call got it by its
    /// external key. Returns whether it did.
    ///
    /// Somebody who only saw the draft in a list and changed nothing does not keep it.
    pub fn delete_unused_draft(&self, made: &Simulation) -> Result<bool, ApiError> {
        self.store.delete_unused_draft(made)
    }
}

/// A name for a copy that no other simulation has. What tells copies apart is at the front,
/// because a long name is cut at its end. A copy of a copy is named after the first original.
fn copy_name(original: &str, taken: &HashSet<String>) -> String {
    let original = first_original(original);
    let mut number = 1;
    loop {
        let name = match number {
            1 => format!("Copy of {original}"),
            _ => format!("Copy {number} of {original}"),
        };
        let name: String = name.chars().take(limits::SIMULATION_NAME).collect();
        let name = name.trim_end().to_owned();
        if !taken.contains(&name) {
            return name;
        }
        number += 1;
    }
}

/// The name without what [`copy_name`] puts in front of it.
fn first_original(name: &str) -> &str {
    let rest = name.strip_prefix("Copy ").and_then(|rest| {
        rest.trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start()
            .strip_prefix("of ")
    });
    rest.unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_differ_where_a_long_name_is_not_cut() {
        let mut taken = HashSet::new();
        let mut copy = |of: &str| {
            let name = copy_name(of, &taken);
            assert!(name.chars().count() <= limits::SIMULATION_NAME);
            taken.insert(name.clone());
            name
        };
        assert_eq!(copy("Prices"), "Copy of Prices");
        assert_eq!(copy("Prices"), "Copy 2 of Prices");
        assert_eq!(copy("Copy of Prices"), "Copy 3 of Prices");
        assert_eq!(copy("Copy 12 of Prices"), "Copy 4 of Prices");
        // Names that only look alike.
        assert_eq!(copy("Copy offer"), "Copy of Copy offer");
        assert_eq!(copy("Marketing copy"), "Copy of Marketing copy");
        let long = "é".repeat(limits::SIMULATION_NAME);
        assert!(copy(&long).starts_with("Copy of é"));
        assert!(copy(&long).starts_with("Copy 2 of é"));
    }
}
