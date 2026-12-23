//! The runtime that every model call and every run lives on.

use std::sync::{Mutex, OnceLock, PoisonError};

use tokio::runtime::Runtime;

use crate::error::ApiError;

/// The runtime every model call and run lives on. Created on first use, and tried again after
/// a failure.
pub(crate) fn runtime() -> Result<&'static Runtime, ApiError> {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    static START: Mutex<()> = Mutex::new(());
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    // One at a time: a second one could not be dropped here again.
    let _start = START.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .thread_name("current-core")
        .enable_all()
        .build()
        .map_err(|error| {
            ApiError::internal(
                "Current could not start. Close some other programs, then try again.",
            )
            .with_detail(error)
        })?;
    Ok(RUNTIME.get_or_init(|| runtime))
}
