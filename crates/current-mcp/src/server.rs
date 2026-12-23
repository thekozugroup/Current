//! The protocol side: what the server says about itself, the tool list, and dispatch.
//! `rmcp` handles the handshake, version negotiation, ping and cancellation.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use current_core::{Core, SimulationStatus};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
};

use crate::{error::ToolError, tools};

const INSTRUCTIONS: &str = "\
Current runs simulations: a population of model-written personas reads a scenario, talks \
it over for a few rounds and is polled before and after. Use it to see how an \
announcement, price, policy or message might be received, and to compare variants. \
Results are simulated reactions, not a forecast of what real people will do.

A model endpoint (provider) is needed once: list_providers, then add_provider if empty. \
The quickest path is `simulate`. To test one change, run a baseline, use \
duplicate_simulation to change one factor, run the copy, then compare_simulations. \
Spaces are projects that group simulations. The Current desktop app shows the same data. \
A run stops if this server is closed.";

/// How long to let runs record that they stopped when the server exits.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(crate) struct Server {
    pub(crate) core: Arc<Core>,
    /// Runs this process started, with when, to tell them from later runs elsewhere.
    started: Arc<Mutex<HashMap<String, Option<String>>>>,
    tools: Arc<Vec<Tool>>,
}

impl Server {
    pub(crate) fn new(core: Arc<Core>) -> Self {
        Self {
            core,
            started: Arc::default(),
            tools: Arc::new(tools::definitions()),
        }
    }

    fn started(&self) -> MutexGuard<'_, HashMap<String, Option<String>>> {
        self.started.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a run that lives in this process.
    pub(crate) fn remember(&self, id: &str) {
        let at = self.core.simulation(id).ok().and_then(|s| s.started_at);
        self.started().insert(id.to_owned(), at);
    }

    /// Stops the runs that would be lost with this process, so that they are stored as
    /// cancelled with what they collected, not left looking alive.
    pub(crate) async fn shutdown(&self) {
        let mine: Vec<(String, Option<String>)> = self.started().drain().collect();
        let running = |id: &str, at: &Option<String>| {
            self.core
                .simulation(id)
                .is_ok_and(|s| s.status == SimulationStatus::Running && s.started_at == *at)
        };
        for (id, at) in &mine {
            if running(id, at)
                && let Err(error) = self.core.cancel_simulation(id)
            {
                tracing::warn!("Could not stop a run while closing: {error}");
            }
        }
        let deadline = Instant::now() + SHUTDOWN_GRACE;
        while Instant::now() < deadline && mine.iter().any(|(id, at)| running(id, at)) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "current-mcp",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items((*self.tools).clone()))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools.iter().find(|tool| tool.name == name).cloned()
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if self.get_tool(&request.name).is_none() {
            return Err(ErrorData::invalid_params(
                format!("Unknown tool: {}", request.name),
                None,
            ));
        }
        let outcome = tools::call(self, &request.name, request.arguments, &context).await;
        Ok(match outcome {
            Ok(reply) => {
                let mut result = CallToolResult::success(vec![ContentBlock::text(reply.text)]);
                result.structured_content = Some(reply.structured);
                result
            }
            // No structured content: it would not match the tool's output schema.
            Err(error) => failure(&error),
        }
        .into())
    }
}

fn failure(error: &ToolError) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(error.text())])
}
