//! What a run costs, and whether this server would allow it.

use current_core::Estimate;

use crate::{ledger::smaller_run, output, server::Server};

pub(super) fn cost(estimate: &Estimate) -> output::Cost {
    output::Cost {
        calls: estimate.calls,
        max_calls: estimate.max_calls,
        prompt_tokens: estimate.prompt_tokens,
        completion_tokens: estimate.completion_tokens,
    }
}

/// Why this server would refuse a run now, in advance. The engine decides when it starts.
pub(super) fn over_limit(server: &Server, estimate: &Estimate) -> Option<String> {
    let (most, limit) = (estimate.max_calls, server.ledger.limits.calls);
    if most > limit {
        return Some(format!(
            "This run can send up to {most} requests to the endpoint and this server allows {limit} for one run, so it will refuse this one. {}",
            smaller_run()
        ));
    }
    server.ledger.shortage(&server.core, most)
}
