//! The endpoints. Their keys are in a file of their own, and so are header values that count as
//! credentials.

use std::{collections::BTreeMap, path::Path};

use rusqlite::{OptionalExtension, Row, params};

use super::{
    Store, Wait, file, found, lock, migrations,
    rows::{from_json, from_word, json, word},
};
use crate::{error::ApiError, model::Provider, util::off_worker};

/// Provider row as stored: key source and warning are not known here, and secret header
/// values are placeholders.
pub(crate) type ProviderRow = Provider;

impl Store {
    pub(crate) fn providers(&self) -> Result<Vec<ProviderRow>, ApiError> {
        self.read(|c| {
            let mut statement =
                c.prepare_cached("SELECT * FROM providers ORDER BY created_at, rowid")?;
            let rows = statement.query_map([], provider_row)?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
    }

    pub(crate) fn provider(&self, id: &str) -> Result<ProviderRow, ApiError> {
        self.read(|c| {
            c.query_row("SELECT * FROM providers WHERE id = ?1", [id], provider_row)
                .optional()?
                .ok_or_else(|| ApiError::not_found("endpoint"))
        })
    }

    /// Inserts a provider or replaces the one with the same id.
    pub(crate) fn save_provider(&self, provider: &ProviderRow) -> Result<(), ApiError> {
        self.write(|t| {
        t.execute(
            "INSERT INTO providers (id, name, kind, base_url, default_model, models, headers, api_key_env, timeout_secs, created_at, updated_at, tested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, base_url = excluded.base_url,
                default_model = excluded.default_model, models = excluded.models, headers = excluded.headers,
                api_key_env = excluded.api_key_env, timeout_secs = excluded.timeout_secs, updated_at = excluded.updated_at,
                tested_at = excluded.tested_at",
            params![
                provider.id,
                provider.name,
                word(&provider.kind)?,
                provider.base_url,
                provider.default_model,
                json(&provider.models)?,
                json(&provider.headers)?,
                provider.api_key_env,
                provider.timeout_secs,
                provider.created_at,
                provider.updated_at,
                provider.tested_at,
            ],
        )?;
        Ok(())
        })
    }

    /// Keeps when a provider was tested, unless somebody changed it since it was read. Says
    /// whether it could: with [`Wait::Never`], not while somebody else is writing.
    pub(crate) fn set_tested(
        &self,
        provider: &ProviderRow,
        at: Option<&str>,
        wait: Wait,
    ) -> Result<bool, ApiError> {
        let kept = self.write_waiting(wait, |t| {
            Ok(t.execute(
                "UPDATE providers SET tested_at = ?3 WHERE id = ?1 AND updated_at = ?2",
                params![provider.id, provider.updated_at, at],
            )?)
        })?;
        Ok(kept.is_some())
    }

    pub(crate) fn delete_provider(&self, id: &str) -> Result<(), ApiError> {
        self.write(|t| {
            let changed = t.execute("DELETE FROM providers WHERE id = ?1", [id])?;
            found(changed, "endpoint")
        })
    }

    /// Moves header values that count as credentials out of the database. `keep` gets
    /// them by provider id and must store them before they are removed here.
    pub(crate) fn move_headers(
        &self,
        data_dir: &Path,
        mut keep: impl FnMut(&str, BTreeMap<String, String>) -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        let mut moved = false;
        for mut provider in self.providers()? {
            let found = migrations::hide(&mut provider.headers);
            if found.is_empty() {
                continue;
            }
            keep(&provider.id, found)?;
            let headers = json(&provider.headers)?;
            self.write(|t| {
                Ok(t.execute(
                    "UPDATE providers SET headers = ?2 WHERE id = ?1",
                    [&provider.id, &headers],
                )?)
            })?;
            moved = true;
        }
        if moved {
            // The old text is still in free pages, in the log and in copies made by an
            // earlier upgrade. Another process may be reading, so this is best effort.
            let old = "removing old header values";
            let cleaned = off_worker(|| {
                lock(&self.writer).execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
            });
            if let Err(error) = cleaned {
                self.trace.dropped(old, &error.into());
            }
            for backup in file::backups(data_dir) {
                if let Err(error) = migrations::hide_headers(&data_dir.join(backup)) {
                    self.trace.dropped(old, &error);
                }
            }
        }
        Ok(())
    }
}

fn provider_row(row: &Row<'_>) -> rusqlite::Result<ProviderRow> {
    let blank = Provider::blank(
        row.get("id")?,
        from_word(row, "kind")?,
        row.get("created_at")?,
    );
    Ok(Provider {
        name: row.get("name")?,
        base_url: row.get("base_url")?,
        default_model: row.get("default_model")?,
        models: from_json(row, "models")?,
        headers: from_json(row, "headers")?,
        api_key_env: row.get("api_key_env")?,
        timeout_secs: row.get("timeout_secs")?,
        updated_at: row.get("updated_at")?,
        tested_at: row.get("tested_at")?,
        ..blank
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn what_goes_wrong_in_cleaning_up_is_in_the_record() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        lock(&store.writer)
            .execute(
                "INSERT INTO providers (id, name, kind, base_url, headers, created_at, updated_at)
                 VALUES ('p', 'P', 'openai', 'http://h', '{\"X-Gateway\":\"plain-secret\"}', '', '')",
                [],
            )
            .unwrap();
        fs::write(dir.path().join("current.backup-v3.db"), "plain-secret").unwrap();
        store.move_headers(dir.path(), |_, _| Ok(())).unwrap();
        let text = fs::read_to_string(dir.path().join(crate::trace::FILE)).unwrap();
        assert!(text.contains("removing old header values: "), "{text}");
        assert!(!text.contains("plain-secret"), "{text}");
    }
}
