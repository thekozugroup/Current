//! Whether a setup can run, with what, and what it will cost.

use std::sync::Arc;

use super::{Core, endpoint_keys::endpoint};
use crate::{
    api::validate,
    engine::{self, Estimate},
    error::{ApiError, ErrorCode, FieldError},
    model::{Provider, SimulationConfig},
    providers::{self, Endpoint, Gate, ModelClient},
    secrets::ProviderSecrets,
    statement,
    util::{clip, one_line},
};

/// What a run needs besides its setup.
pub(super) struct Prepared {
    pub(super) client: Arc<dyn ModelClient>,
    /// The endpoint with the secrets the client has.
    pub(super) provider: Provider,
    pub(super) secrets: ProviderSecrets,
    pub(super) model: String,
}

pub(super) const NO_MODEL: &str = "Choose a model, or set a default model for the endpoint.";

impl Core {
    /// Everything `simulations/run` would refuse this setup for, by field. Empty when it
    /// can run. Asks no endpoint, so a wrong key only shows when the run starts.
    pub fn check_setup(&self, config: &SimulationConfig) -> Result<Vec<FieldError>, ApiError> {
        let mut config = config.clone();
        validate::normalize(&mut config);
        match self.prepare(&config, None) {
            Ok(_) => Ok(Vec::new()),
            Err(error) if !error.fields.is_empty() => Ok(error.fields),
            Err(error) => Err(error),
        }
    }

    /// Checks a tidy setup and connects it to its endpoint, without a request.
    pub(super) fn prepare(
        &self,
        config: &SimulationConfig,
        gate: Option<Arc<dyn Gate>>,
    ) -> Result<Prepared, ApiError> {
        let mut fields = validate::problems(config, true);
        let mut problem = |field: &str, message: String| {
            fields.push(FieldError {
                field: field.to_owned(),
                message,
                reason: None,
            });
        };
        let mut prepared = None;
        if let Some(id) = &config.provider_id {
            match self.store.provider(id) {
                Ok(provider) => {
                    let model = if config.model.is_empty() {
                        provider.default_model.clone()
                    } else {
                        config.model.clone()
                    };
                    if model.is_empty() {
                        problem("config.model", NO_MODEL.to_owned());
                    }
                    let secrets = self.secrets.get(id)?;
                    let client = endpoint(&provider, &secrets, self.options.retry)
                        .and_then(|endpoint| providers::connect(Endpoint { gate, ..endpoint }));
                    match client {
                        Ok(client) => {
                            prepared = Some(Prepared {
                                client,
                                provider,
                                secrets,
                                model,
                            });
                        }
                        Err(error) => problem("config.providerId", error.to_string()),
                    }
                }
                Err(error) if error.code == ErrorCode::NotFound => problem(
                    "config.providerId",
                    "The endpoint for this simulation was deleted. Choose another one.".to_owned(),
                ),
                Err(error) => return Err(error),
            }
        }
        match prepared {
            Some(prepared) if fields.is_empty() => Ok(prepared),
            _ => Err(ApiError::invalid(fields)),
        }
    }

    /// What a setup will cost, and what keeps it from running. Values out of range fail,
    /// because their cost means nothing.
    pub fn estimate(&self, mut config: SimulationConfig) -> Result<Estimate, ApiError> {
        validate::normalize(&mut config);
        validate::config(&config, false)?;
        let problems = self
            .check_setup(&config)
            .or_else(|error| match error.code {
                // The cost is known without the keys. A run would stop at this.
                ErrorCode::Storage => Ok(vec![FieldError {
                    field: "config.providerId".to_owned(),
                    message: error.message,
                    reason: error.reason,
                }]),
                _ => Err(error),
            })?;
        Ok(engine::estimate(&config, problems))
    }

    /// [`Core::estimate_for`] with the setup as it is saved.
    pub fn estimate_saved(&self, id: &str) -> Result<Estimate, ApiError> {
        self.estimate_for(id, self.store.simulation(id)?.config)
    }

    /// Like [`Core::estimate`] for changes to an existing simulation. Also warns when the
    /// user's own statement was written for another question or states a factor value that is
    /// another one now.
    pub fn estimate_for(&self, id: &str, config: SimulationConfig) -> Result<Estimate, ApiError> {
        let mut config = config;
        validate::normalize(&mut config);
        let mut estimate = self.estimate(config.clone())?;
        let before = self.store.simulation(id)?.config;
        let origin = self.store.statement_origin(id)?;
        let origin = statement::carry_over(&before, &origin, &mut config);
        if !config.proposition.is_empty() && origin.asks_something_else(&config.question) {
            estimate.warnings.push(
                "Your statement was written for another question. Check it, or clear it to get a new one."
                    .to_owned(),
            );
        }
        for factor in origin.outdated(&config.proposition, &config.factors) {
            estimate.warnings.push(format!(
                "Your statement mentions “{}” while “{}” has changed. Change it, or clear it to get a new one.",
                clip(&one_line(&factor.value), 80),
                clip(&one_line(&factor.name), 80)
            ));
        }
        Ok(estimate)
    }
}
