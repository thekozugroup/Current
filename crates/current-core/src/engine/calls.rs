//! One call to the model within a run: how it is sent, dropped when the run stops, and
//! counted, and when failures end the run.

use std::future::Future;

use futures_util::{StreamExt, stream};
use serde_json::Value;

use super::{Run, Stop, prompts::Prompt};
use crate::{
    error::Failure,
    model::Usage,
    providers::{
        ChatRequest, ProviderError, Role,
        json::{AskError, Reading, Wanted, ask, ask_until_clear},
    },
};

/// Why one call gave nothing.
pub(crate) enum CallError {
    /// The run is stopping, so the call was dropped.
    Stopped,
    /// The call failed for good.
    Failed(Failure),
}

impl Run {
    /// Sends one request for JSON. Counts usage, and stops the run when the endpoint
    /// turns out to be unusable.
    pub(crate) async fn call<T>(
        &self,
        (system, user): Prompt,
        temperature: f64,
        max_tokens: u32,
        read: impl Fn(&Value) -> Result<T, String>,
    ) -> Result<T, CallError> {
        let request = self.request(system, user, temperature, max_tokens);
        let mut usage = Usage::default();
        let work = ask(self.client.as_ref(), request, &mut usage, read);
        let result = self.unless_stopped(work).await?;
        self.finish_call(result, &usage)
    }

    /// Like [`Run::call`], and asks once more when a reply leaves something unclear.
    pub(crate) async fn call_until_clear<T: Reading>(
        &self,
        (system, user): Prompt,
        temperature: f64,
        max_tokens: u32,
        read: impl Fn(&Value, Wanted) -> Result<T, String>,
    ) -> Result<T, CallError> {
        let request = self.request(system, user, temperature, max_tokens);
        let mut usage = Usage::default();
        let work = ask_until_clear(self.client.as_ref(), request, &mut usage, read);
        let result = self.unless_stopped(work).await?;
        self.finish_call(result, &usage)
    }

    fn request(
        &self,
        system: String,
        user: String,
        temperature: f64,
        max_tokens: u32,
    ) -> ChatRequest {
        ChatRequest {
            model: self.model.clone(),
            system,
            turns: vec![(Role::User, user)],
            temperature,
            max_tokens,
            json: true,
        }
    }

    /// Waits for a call, or `None` when the run stops first.
    async fn unless_stopped<T>(
        &self,
        work: impl Future<Output = T>,
    ) -> Result<Option<T>, CallError> {
        if let Some(reason) = self.live().given_up.clone() {
            return Err(CallError::Failed(reason));
        }
        Ok(tokio::select! {
            biased;
            () = self.stop.cancelled() => None,
            // Both can happen while `work` holds its thread. A run that was stopped is not one
            // that failed.
            result = work => (!self.stop.is_cancelled()).then_some(result),
        })
    }

    /// Adds up what a call took, also when the run stopped before it was over.
    fn finish_call<T>(
        &self,
        result: Option<Result<T, AskError>>,
        usage: &Usage,
    ) -> Result<T, CallError> {
        let mut live = self.live();
        live.usage.prompt_tokens += usage.prompt_tokens;
        live.usage.completion_tokens += usage.completion_tokens;
        let result = match result {
            // Held back, see [`RunGate`]. The run is stopping.
            None | Some(Err(AskError::Provider(ProviderError::NotSent(_)))) => {
                return Err(CallError::Stopped);
            }
            Some(result) => result,
        };
        live.usage.steps += 1;
        let error = match result {
            Ok(value) => {
                live.failures_in_a_row = 0;
                live.done += 1;
                return Ok(value);
            }
            Err(error) => error,
        };
        live.usage.failed_calls += 1;
        live.failures_in_a_row += 1;
        live.done += 1;
        let hopeless = matches!(&error, AskError::Provider(error) if error.is_fatal());
        // One odd reply is no reason to stop, but nothing except failures is.
        let patience = if self.gate.pace.is_closed() {
            // It was asked often enough already, see [`Pace`].
            1
        } else if hopeless {
            3
        } else {
            (self.config.concurrency * 2).max(8)
        };
        let failure = Failure::from(&error);
        if live.failures_in_a_row >= patience {
            if live.answered {
                live.given_up = Some(failure.clone());
            } else if live.fatal.is_none() {
                live.fatal = Some(failure.clone());
                self.stop.cancel();
            }
        }
        let doing = format!("asking the model, in the phase {:?}", live.progress.phase);
        drop(live);
        // Always, because of several failed calls the run may tell only one reason.
        let trace = &self.store.trace;
        trace.write(&doing, &failure.message, error.detail());
        Err(CallError::Failed(failure))
    }

    /// Runs one future per item, `concurrency` at a time, and returns the results in the
    /// order of the items.
    pub(crate) async fn each<I, T, F>(&self, items: Vec<I>, work: impl Fn(I) -> F) -> Vec<T>
    where
        F: Future<Output = T>,
    {
        let work = &work;
        let mut results: Vec<(usize, T)> = stream::iter(items.into_iter().enumerate())
            .map(|(index, item)| async move { (index, work(item).await) })
            .buffer_unordered(self.config.concurrency.max(1) as usize)
            .inspect(|_| self.tick())
            .collect()
            .await;
        results.sort_by_key(|(index, _)| *index);
        results.into_iter().map(|(_, result)| result).collect()
    }
}

impl CallError {
    pub(super) fn into_stop(self) -> Stop {
        match self {
            Self::Stopped => Stop::Cancelled,
            Self::Failed(failure) => Stop::Failed(failure),
        }
    }
}
