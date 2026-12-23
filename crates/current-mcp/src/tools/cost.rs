//! What a run costs and has cost, and whether this server would allow it.

use current_core::{Estimate, Usage};

use crate::{ledger::smaller_run, output, server::Server};

pub(super) fn cost(estimate: &Estimate) -> output::Cost {
    output::Cost {
        calls: estimate.calls,
        max_calls: estimate.max_calls,
        prompt_tokens: estimate.prompt_tokens,
        completion_tokens: estimate.completion_tokens,
    }
}

pub(super) fn usage_out(usage: &Usage) -> output::Usage {
    output::Usage {
        calls: usage.calls,
        failed_calls: usage.failed_calls,
        prompt_tokens: usage.prompt_tokens,
        completion_tokens: usage.completion_tokens,
        duration_ms: usage.duration_ms,
    }
}

pub(super) fn cost_text(estimate: &output::Cost, usage: &output::Usage) -> String {
    format!(
        "Used {} requests to the endpoint ({} steps failed), {} tokens sent and {} received. Estimated: {} requests ({} at most), {} tokens sent, {} received.",
        usage.calls,
        usage.failed_calls,
        usage.prompt_tokens,
        usage.completion_tokens,
        estimate.calls,
        estimate.max_calls,
        estimate.prompt_tokens,
        estimate.completion_tokens
    )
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
