//! How far a run is, as others see it.

use std::time::{Duration, Instant};

use super::{Run, Step, Stop};
use crate::{error::ErrorCode, model::Phase};

/// Least time between two progress writes.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

impl Run {
    pub(crate) fn begin(&self, phase: Phase, steps: usize, message: &str) -> Step<()> {
        if self.stop.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let mut live = self.live();
        live.progress.phase = phase;
        live.progress.step_done = 0;
        live.progress.step_total = u32::try_from(steps).unwrap_or(u32::MAX);
        message.clone_into(&mut live.progress.message);
        live.written = None;
        drop(live);
        self.save_progress();
        Ok(())
    }

    pub(crate) fn tick(&self) {
        let mut live = self.live();
        live.progress.step_done = (live.progress.step_done + 1).min(live.progress.step_total);
        drop(live);
        self.save_progress();
    }

    fn save_progress(&self) {
        let (progress, usage) = {
            let mut live = self.live();
            if live.written.is_some_and(|at| at.elapsed() < PROGRESS_EVERY) {
                return;
            }
            live.written = Some(Instant::now());
            live.usage.duration_ms = elapsed_ms(live.started);
            let fraction = f64::from(live.done) / f64::from(live.expected.max(1));
            live.progress.fraction = live
                .progress
                .fraction
                .max(crate::util::round_to(fraction.min(0.99), 3));
            (live.progress.clone(), live.usage.clone())
        };
        // Progress is a courtesy. Losing one update must not end a run.
        match self.writer().progress(&progress, &usage) {
            Ok(()) => {}
            Err(error) if error.code == ErrorCode::Busy => {
                let mut live = self.live();
                live.written = None;
                live.held_up = true;
            }
            Err(error) => self.dropped("saving the progress of a run", &error),
        }
    }

    /// Saves the progress when the database was busy the last time.
    pub(super) fn retry_progress(&self) {
        let held_up = std::mem::take(&mut self.live().held_up);
        if held_up {
            self.save_progress();
        }
    }
}

pub(super) fn elapsed_ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}
