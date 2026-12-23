//! A short record for whoever helps a user later: errors that Current got over by itself,
//! and what the system reported behind an error that the user saw.
//!
//! The file never has what an endpoint said, and texts that look like a key are left out.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use crate::{
    error::ApiError,
    keys,
    util::{clip, now, private_file},
};

/// Name of the file in the data folder.
pub(crate) const FILE: &str = "current.log";

/// Size at which the older half goes.
const LARGEST: u64 = 64 * 1024;

/// How long the same line is not written again: a full disk fails every two seconds.
const QUIET: Duration = Duration::from_secs(600);

/// Lines remembered for that.
const REMEMBERED: usize = 32;

/// Handle to `current.log` in a data folder.
#[derive(Debug)]
pub(crate) struct Trace {
    path: PathBuf,
    recent: Mutex<Vec<(String, Instant)>>,
}

impl Trace {
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(FILE),
            recent: Mutex::default(),
        }
    }

    /// Records an error that is otherwise dropped. `doing` says what failed, as in "saving
    /// the progress of a run".
    pub(crate) fn dropped(&self, doing: &str, error: &ApiError) {
        self.write(doing, &error.message, error.detail.as_deref());
    }

    /// Takes the detail out of an error that goes on to the user, and records it. Without
    /// one, the error says it all.
    pub(crate) fn noted<T>(&self, doing: &str, result: Result<T, ApiError>) -> Result<T, ApiError> {
        result.map_err(|mut error| {
            if let Some(detail) = error.detail.take() {
                self.write(doing, &error.message, Some(&detail));
            }
            error
        })
    }

    pub(crate) fn write(&self, doing: &str, message: &str, detail: Option<&str>) {
        let text = match detail {
            Some(detail) => format!("{message} ({detail})"),
            None => message.to_owned(),
        };
        let line = format!("{doing}: {}", without_keys(&text));
        let mut recent = self.recent.lock().unwrap_or_else(PoisonError::into_inner);
        recent.retain(|(_, at)| at.elapsed() < QUIET);
        if recent.iter().any(|(known, _)| *known == line) {
            return;
        }
        // There is nobody left to tell when even this fails.
        let _ = self.append(&line);
        if recent.len() >= REMEMBERED {
            recent.remove(0);
        }
        recent.push((line, Instant::now()));
    }

    /// The app and the server may write at once. Each line is one write to the end of the
    /// file, so lines stay whole.
    fn append(&self, line: &str) -> std::io::Result<()> {
        if fs::metadata(&self.path).is_ok_and(|file| file.len() > LARGEST) {
            self.shorten()?;
        }
        let mut file = private_file(&self.path, File::options().append(true).create(true))?;
        file.write_all(format!("{} {line}\n", now()).as_bytes())
    }

    /// Keeps the newer half. A line that another process adds in this moment can get lost.
    fn shorten(&self) -> std::io::Result<()> {
        let text = fs::read_to_string(&self.path)?;
        let half = text.len() / 2;
        let kept = text
            .char_indices()
            .find(|(at, c)| *at >= half && *c == '\n')
            .and_then(|(at, _)| text.get(at + 1..))
            .unwrap_or_default();
        fs::write(&self.path, kept)
    }
}

/// The text on one line, with `[hidden]` in place of every word that could be a key.
fn without_keys(text: &str) -> String {
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|word| keys::find(word).map_or(word, |_| "[hidden]"))
        .collect();
    clip(&words.join(" "), 500)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    /// Built here, so that no scanner takes this file for a leak.
    fn key() -> String {
        format!("sk-{}", "a1B2c3D4e5F6".repeat(4))
    }

    fn written(dir: &Path) -> String {
        fs::read_to_string(dir.join(FILE)).unwrap_or_default()
    }

    #[test]
    fn a_dropped_error_is_found_without_its_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let error = ApiError {
            remote_text: Some(format!("The endpoint got {}", key())),
            ..ApiError::new(
                ErrorCode::Storage,
                format!("No room for {}\nor \"{}\".", key(), key()),
            )
        };
        Trace::new(dir.path()).dropped("ending a run", &error);
        let text = written(dir.path());
        assert!(
            text.contains("Z ending a run: No room for [hidden]"),
            "{text}"
        );
        assert!(!text.contains("a1B2") && !text.contains("got"), "{text}");
        assert_eq!(text.lines().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.path().join(FILE)).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn what_the_system_reported_is_recorded_once_and_goes_no_further() {
        let dir = tempfile::tempdir().unwrap();
        let trace = Trace::new(dir.path());
        let plain = Err::<(), _>(ApiError::not_found("space"));
        trace.noted("a request", plain).unwrap_err();
        assert_eq!(written(dir.path()), "");
        let error = ApiError::not_found("space").with_detail(format!("code 5, {}", key()));
        let error = trace.noted("reading", Err::<(), _>(error)).unwrap_err();
        assert_eq!(error.detail, None);
        trace.noted("a request", Err::<(), _>(error)).unwrap_err();
        let text = written(dir.path());
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(
            text.contains(" reading: This space no longer exists."),
            "{text}"
        );
        assert!(text.contains("(code 5, [hidden]"), "{text}");
    }

    #[test]
    fn the_same_error_is_written_once_and_the_file_stays_small() {
        let dir = tempfile::tempdir().unwrap();
        let trace = Trace::new(dir.path());
        for _ in 0..50 {
            trace.dropped("beating", &ApiError::internal("Again."));
        }
        assert_eq!(written(dir.path()).lines().count(), 1);
        for index in 0..400 {
            let text = format!("{index} {}", "long story ".repeat(40));
            trace.dropped("counting", &ApiError::internal(text));
        }
        let text = written(dir.path());
        assert!(text.len() < 70 * 1024, "{}", text.len());
        // The newest are there, and each line is whole.
        assert!(text.contains("counting: 399 "));
        assert!(text.lines().all(|line| line.starts_with("20")));
    }
}
