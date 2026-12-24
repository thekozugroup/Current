//! The engine behind Current: storage, model endpoints, the simulation pipeline and
//! metrics.
//!
//! Two ways in:
//!
//! - [`dispatch`] takes a route name and a JSON body, for the desktop app.
//! - [`Core`] has the same operations as typed methods, for the MCP server and tests.
//!
//! Both share one database, so a run started from either shows up in the other.

mod api;
#[cfg(feature = "fixture")]
pub mod cases;
#[cfg(feature = "contract")]
pub mod contract;
mod core;
mod engine;
mod error;
mod figures;
mod keys;
mod layout;
pub mod limits;
mod matching;
mod metrics;
mod model;
mod parts;
pub mod providers;
mod report;
mod sample;
mod secrets;
mod statement;
mod storage;
mod trace;
mod util;

pub use api::{dispatch, types::*};
pub use core::{Core, CoreOptions, SimulationPage};
pub use engine::{CallBreakdown, Estimate, SegmentSize};
pub use error::{ApiError, ErrorCode, ErrorReason, FieldError, HeldBack};
pub use metrics::*;
pub use model::*;
pub use report::{Finding, Report};
pub use secrets::Secret;

/// Wording and rules that the MCP server shares with the engine, so that they cannot drift.
pub mod words {
    pub use crate::{
        figures::{
            difference, fixed, interval, is_nothing, leaves_out_zero, no_points, percent, points,
            points_difference, points_interval, read_alike, signed,
        },
        keys::starts_like_a_key,
        report::{
            export::{counts, doubt, share},
            left_out,
        },
    };
}

pub use storage::{INTERRUPTED, SimulationPageRequest};
