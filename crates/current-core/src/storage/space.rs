//! Giving the space of deleted runs back to the disk.
//!
//! SQLite keeps the pages of what was deleted and fills them again later. That is right for
//! small things. A deleted run can be 20 MB and more, which nobody expects to stay.

use rusqlite::Connection;

use super::{Store, lock};
use crate::{error::ApiError, util::off_worker};

/// Free space that is worth the work, in bytes.
const WORTH_IT: i64 = 8 * 1024 * 1024;

/// Pages given back in one go, 4 MB of the usual size. Others can write in between.
const AT_ONCE: u32 = 1_000;

/// The value of `PRAGMA auto_vacuum` for a file that can give back pages one by one.
pub(super) const INCREMENTAL: i64 = 2;

impl Store {
    /// Whether [`Store::give_back`] has something to do. Cheap.
    pub(crate) fn has_space_to_give_back(&self) -> Result<bool, ApiError> {
        self.read(|c| Ok(free(c)? >= WORTH_IT && !is_running(c)?))
    }

    /// Makes the file smaller when much of it is free. Leaves it alone during a run, whichever
    /// program that belongs to: the next deletion or start of a program finds the space again.
    /// A file from an earlier version is written anew once, which can take seconds and holds
    /// up whoever wants to write.
    pub(crate) fn give_back(&self) -> Result<(), ApiError> {
        if !self.has_space_to_give_back()? {
            return Ok(());
        }
        loop {
            let before = self.read(free)?;
            off_worker(|| -> rusqlite::Result<()> {
                let writer = lock(&self.writer);
                if number(&writer, "auto_vacuum")? == INCREMENTAL {
                    writer.execute_batch(&format!("PRAGMA incremental_vacuum({AT_ONCE})"))
                } else {
                    writer.execute_batch("VACUUM")
                }
            })?;
            // The rest keeps for later when a run has started meanwhile.
            let (after, busy) = self.read(|c| Ok((free(c)?, is_running(c)?)))?;
            if after == 0 || after >= before || busy {
                break;
            }
        }
        // The file itself shrinks when the log is written back to it.
        off_worker(|| lock(&self.writer).execute_batch("PRAGMA wal_checkpoint(TRUNCATE)"))?;
        Ok(())
    }
}

/// Bytes in the file that hold nothing.
fn free(c: &Connection) -> Result<i64, ApiError> {
    Ok(number(c, "freelist_count")? * number(c, "page_size")?)
}

fn number(c: &Connection, pragma: &str) -> rusqlite::Result<i64> {
    c.query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))
}

fn is_running(c: &Connection) -> Result<bool, ApiError> {
    Ok(c.query_row(
        "SELECT EXISTS (SELECT 1 FROM simulations WHERE status = 'running')",
        [],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, time::Duration};

    use rusqlite::Connection;

    use super::*;
    use crate::{
        core::{Core, CoreOptions},
        storage::migrations::MIGRATIONS,
    };

    fn size(dir: &Path) -> u64 {
        fs::metadata(dir.join("current.db")).unwrap().len()
    }

    /// Adds a simulation with so many MB in it.
    fn add(db: &Connection, id: &str, status: &str, megabytes: u32) {
        db.pragma_update(None, "foreign_keys", true).unwrap();
        db.execute_batch(&format!(
            "INSERT OR IGNORE INTO spaces VALUES ('s', 'Space', '', '', '');
             INSERT INTO simulations (id, space_id, name, status, config, progress, usage, heartbeat_at, created_at, updated_at)
                VALUES ('{id}', 's', 'x', '{status}', '{{}}', '{{}}', '{{}}', unixepoch() + 1000, '', '');
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {megabytes})
             INSERT INTO issues (simulation_id, phase, message)
                SELECT '{id}', 'rounds', printf('%.1000000c', 'x') FROM n;"
        ))
        .unwrap();
    }

    fn shrinks(dir: &Path, below: u64) -> bool {
        (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            size(dir) < below
        })
    }

    /// In a new file and in one from an earlier version, after a deletion.
    #[test]
    fn a_large_deletion_makes_the_file_smaller() {
        for old in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            if old {
                let db = Connection::open(dir.path().join("current.db")).unwrap();
                MIGRATIONS
                    .iter()
                    .for_each(|step| db.execute_batch(step).unwrap());
                db.pragma_update(None, "user_version", MIGRATIONS.len() as i64)
                    .unwrap();
            }
            let core = Core::open(dir.path(), CoreOptions::default()).unwrap();
            let db = Connection::open(dir.path().join("current.db")).unwrap();
            add(&db, "large", "completed", 30);
            add(&db, "kept", "completed", 1);
            add(&db, "going", "running", 0);
            db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
            assert!(size(dir.path()) > 30_000_000);

            // Not while somebody runs a simulation.
            core.delete_simulation("large").unwrap();
            assert!(!core.store.has_space_to_give_back().unwrap());
            core.delete_simulation("going").unwrap();
            assert!(
                shrinks(dir.path(), 6_000_000),
                "{old}: {}",
                size(dir.path())
            );
            assert_eq!(core.store.run_data("kept").unwrap().issues.len(), 1);
            let writer = lock(&core.store.writer);
            assert_eq!(number(&writer, "auto_vacuum").unwrap(), INCREMENTAL);
        }
    }

    /// What was deleted during a run goes back the next time Current opens.
    #[test]
    fn space_left_over_goes_back_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        drop(Core::open(dir.path(), CoreOptions::default()).unwrap());
        {
            let db = Connection::open(dir.path().join("current.db")).unwrap();
            add(&db, "large", "completed", 30);
            db.execute_batch("DELETE FROM simulations").unwrap();
        }
        assert!(size(dir.path()) > 30_000_000);
        let _core = Core::open(dir.path(), CoreOptions::default()).unwrap();
        assert!(shrinks(dir.path(), 6_000_000), "{}", size(dir.path()));
    }
}
