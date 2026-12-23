//! What changed in the lists of spaces and simulations since somebody last read them.
//!
//! The database counts the changes itself, with the triggers of migration 11, so nothing that
//! writes to it has to think of this. A caller who sends back the count it knows gets what
//! changed after it. When nothing did, that takes a single row.

use std::sync::PoisonError;

use rusqlite::{Connection, params_from_iter};

use super::{SIMULATION, Store, read_spaces, simulation_row};
use crate::{
    error::ApiError,
    model::{Simulation, Space},
};

/// The lists, or what is new in them.
#[derive(Debug)]
pub(crate) struct Changes {
    /// How many changes there have been. To send along next time.
    pub count: i64,
    /// Whether `simulations` has all of them.
    pub whole: bool,
    /// All spaces. `None` when nothing changed.
    pub spaces: Option<Vec<Space>>,
    /// Newest first.
    pub simulations: Vec<Simulation>,
}

impl Store {
    /// What changed since there were `known` changes. Everything when that is not known, or
    /// when something was deleted since.
    pub(crate) fn changes(&self, known: Option<i64>) -> Result<Changes, ApiError> {
        // The database does not know how these ended, so it cannot count that.
        let unsaved: Vec<String> = (self.missing_ends.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .keys()
            .cloned()
            .collect();
        self.read(|c| {
            let (count, deleted_at): (i64, i64) = c
                .prepare_cached("SELECT count, deleted_at FROM library")?
                .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let known = known.filter(|known| (deleted_at..=count).contains(known));
            let simulations = match known {
                None => select(c, "", &[])?,
                Some(known) if known == count && unsaved.is_empty() => Vec::new(),
                Some(known) => {
                    let others = vec!["?"; unsaved.len()].join(", ");
                    let changed = format!(
                        "WHERE s.id IN (SELECT simulation_id FROM simulation_changes WHERE count > {known})
                            OR s.id IN ({others})"
                    );
                    select(c, &changed, &unsaved)?
                }
            };
            Ok(Changes {
                count,
                whole: known.is_none(),
                spaces: match known {
                    Some(known) if known == count => None,
                    _ => Some(read_spaces(c)?),
                },
                simulations: simulations
                    .into_iter()
                    .map(|simulation| self.with_end(simulation))
                    .collect(),
            })
        })
    }
}

fn select(c: &Connection, which: &str, ids: &[String]) -> Result<Vec<Simulation>, ApiError> {
    Ok(c.prepare(&format!(
        "{SIMULATION} {which} ORDER BY s.created_at DESC, s.rowid DESC"
    ))?
    .query_map(params_from_iter(ids), simulation_row)?
    .collect::<Result<_, _>>()?)
}
