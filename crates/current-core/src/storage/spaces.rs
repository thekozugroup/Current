//! The spaces, which hold the simulations.

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Store, found};
use crate::{
    error::ApiError,
    model::Space,
    util::{now, quoted_last},
};

/// The parts of a new space.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NewSpace<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub description: &'a str,
}

impl Store {
    pub(crate) fn spaces(&self) -> Result<Vec<Space>, ApiError> {
        self.read(read_spaces)
    }

    pub(crate) fn space(&self, id: &str) -> Result<Space, ApiError> {
        self.read(|c| {
            c.query_row(&format!("{SPACE} WHERE s.id = ?1"), [id], space_row)
                .optional()?
                .ok_or_else(|| ApiError::not_found("space"))
        })
    }

    pub(crate) fn insert_space(&self, space: &NewSpace<'_>) -> Result<(), ApiError> {
        self.write(|t| insert_space(t, space))
    }

    /// The space with this name, created when there is none, and whether it is new. One
    /// write transaction, so callers that ask at the same time get the same space.
    pub(crate) fn find_or_insert_space(
        &self,
        id: &str,
        name: &str,
    ) -> Result<(String, bool), ApiError> {
        self.write(|t| {
            let known: Vec<String> = t
                .prepare_cached("SELECT id FROM spaces WHERE name = ?1 LIMIT 2")?
                .query_map([name], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            match known.as_slice() {
                [] => {
                    let space = NewSpace {
                        id,
                        name,
                        description: "",
                    };
                    insert_space(t, &space).map(|()| (id.to_owned(), true))
                }
                [only] => Ok((only.clone(), false)),
                _ => Err(ApiError::conflict(format!(
                    "Several spaces are named {} Use the id of the one you mean.",
                    quoted_last(name)
                ))),
            }
        })
    }

    pub(crate) fn update_space(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute(
                "UPDATE spaces SET name = coalesce(?2, name), description = coalesce(?3, description), updated_at = ?4 WHERE id = ?1",
                params![id, name, description, now()],
            )?;
            found(changed, "space")
        })
    }

    pub(crate) fn delete_space(&self, id: &str) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute("DELETE FROM spaces WHERE id = ?1", [id])?;
            found(changed, "space")
        })
    }

    pub(crate) fn delete_empty_space(&self, id: &str) -> Result<bool, ApiError> {
        self.write(|t| {
            let changed = t.execute(
                "DELETE FROM spaces WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM simulations WHERE space_id = ?1)",
                [id],
            )?;
            Ok(changed > 0)
        })
    }
}

const SPACE: &str = "SELECT s.*, (SELECT count(*) FROM simulations WHERE space_id = s.id) AS simulation_count FROM spaces s";

/// Every space, oldest first.
pub(super) fn read_spaces(connection: &Connection) -> Result<Vec<Space>, ApiError> {
    let mut statement =
        connection.prepare_cached(&format!("{SPACE} ORDER BY s.created_at, s.rowid"))?;
    let rows = statement.query_map([], space_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn insert_space(t: &Connection, space: &NewSpace<'_>) -> Result<(), ApiError> {
    t.execute(
        "INSERT INTO spaces (id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![space.id, space.name, space.description, now()],
    )?;
    Ok(())
}

fn space_row(row: &Row<'_>) -> rusqlite::Result<Space> {
    Ok(Space {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        simulation_count: row.get("simulation_count")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

/// For tests that need any space at all. Its id is `s`.
#[cfg(test)]
pub(crate) const TEST_SPACE: NewSpace<'static> = NewSpace {
    id: "s",
    name: "Space",
    description: "",
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::SimulationConfig, statement::Origin};

    #[test]
    fn deleting_a_space_removes_its_simulations() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store.insert_space(&TEST_SPACE).unwrap();
        store
            .insert_simulation(
                "a",
                "s",
                "One",
                &SimulationConfig::default(),
                &Origin::default(),
            )
            .unwrap();
        assert_eq!(store.space("s").unwrap().simulation_count, 1);
        store.delete_space("s").unwrap();
        assert!(store.simulation("a").is_err());
        let missing = store.insert_simulation(
            "b",
            "s",
            "Two",
            &SimulationConfig::default(),
            &Origin::default(),
        );
        assert_eq!(missing.unwrap_err(), ApiError::not_found("space"));
    }
}
