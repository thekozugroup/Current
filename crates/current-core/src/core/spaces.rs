//! Spaces: the folders that simulations are kept in.

use super::Core;
use crate::{
    api::{
        types::{Deleted, SpaceCreate, SpaceFound, SpaceUpdate},
        validate,
    },
    error::ApiError,
    limits,
    model::Space,
    storage::NewSpace,
    util::new_id,
};

impl Core {
    /// Every space, oldest first.
    pub fn spaces(&self) -> Result<Vec<Space>, ApiError> {
        self.store.spaces()
    }

    /// Creates a space.
    pub fn create_space(&self, request: SpaceCreate) -> Result<Space, ApiError> {
        let name = validate::name(&request.name, "name", limits::SPACE_NAME)?;
        let id = new_id();
        let description = request.description.unwrap_or_default();
        check_description(&description)?;
        self.store.insert_space(&NewSpace {
            id: &id,
            name: &name,
            description: description.trim(),
        })?;
        self.store.space(&id)
    }

    /// The space with exactly this name, created when there is none. Two callers at the same
    /// time, also in two processes, get the same space. Names are not unique: when several
    /// spaces have this one, the call fails with `conflict`.
    pub fn find_or_create_space(&self, name: &str) -> Result<SpaceFound, ApiError> {
        let name = validate::name(name, "name", limits::SPACE_NAME)?;
        let (id, created) = self.store.find_or_insert_space(&new_id(), &name)?;
        Ok(SpaceFound {
            space: self.store.space(&id)?,
            created,
        })
    }

    /// Renames a space or changes its notes.
    pub fn update_space(&self, request: SpaceUpdate) -> Result<Space, ApiError> {
        let name = request
            .name
            .map(|name| validate::name(&name, "name", limits::SPACE_NAME))
            .transpose()?;
        check_description(request.description.as_deref().unwrap_or_default())?;
        self.store.update_space(
            &request.id,
            name.as_deref(),
            request.description.as_deref().map(str::trim),
        )?;
        self.store.space(&request.id)
    }

    /// Deletes a space with all its simulations.
    pub fn delete_space(&self, id: &str) -> Result<Deleted, ApiError> {
        let inside = self.store.simulations(Some(id))?;
        self.store.delete_space(id)?;
        for simulation in inside {
            self.stop_runs(&simulation.id);
        }
        self.give_space_back();
        Ok(Deleted { id: id.to_owned() })
    }

    /// Deletes a space that has no simulation in it, in one step. Returns whether it did. For
    /// a caller that made the space and does not need it after all: somebody else may have
    /// put something in it by now.
    pub fn delete_empty_space(&self, id: &str) -> Result<bool, ApiError> {
        self.store.delete_empty_space(id)
    }
}

fn check_description(description: &str) -> Result<(), ApiError> {
    let mut check = validate::Checker::default();
    check.limit(
        description.trim(),
        validate::DESCRIPTION,
        "description",
        "the description",
    );
    check.finish()
}
