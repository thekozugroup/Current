/** Where a run stands, and why something of it is missing. */
import type { Results, Simulation } from "../../../api/types";
import { providers } from "../../../state/providers";
import { endedEarly, nobodyFelt } from "../../../viz/format";
import type { Subject } from "./subject";

/** What an example has in place of a model. */
export const sampleModel = "Example data, no model used";

/** The name of the endpoint a simulation is set to use, or `null` when it was removed from Settings. */
export const endpointOf = ({ config }: Simulation): string | null =>
  providers().find((provider) => provider.id === config.providerId)?.name ?? null;
/** Said in place of the name of an endpoint that was removed. */
export const removedEndpoint = "No longer in Settings";

/**
 * Where a run that ended early stood: "after round 2", or "in round 3" when some people had their turn in it. `null`
 * before the first round. Every place that names the round takes it from here, so that they name the same one.
 */
export function stoppedAt({ progress }: Simulation, results: Results | null): string | null {
  const reached = results?.opinion.at(-1)?.round ?? 0;
  if (reached > progress.round) return `in round ${reached}`;
  return progress.round > 0 ? `after round ${progress.round}` : null;
}

/** The same in full, as every place says it: "Stopped after round 4 of 6". */
export function stoppedText(simulation: Simulation, results: Results | null): string {
  const where = stoppedAt(simulation, results);
  return where ? `Stopped ${where} of ${simulation.config.rounds}` : "Stopped before round 1 ended";
}

/** Up to which point the numbers of an unfinished run go, or `null` for a finished one. */
export function asOf(simulation: Simulation, results: Results | null): string | null {
  const last = results?.opinion.at(-1);
  if (simulation.status === "completed" || !last) return null;
  if (last.stage === "final") return "After the final poll";
  if (last.stage !== "round") return "After the first answers";
  const { rounds } = simulation.config;
  const partly = endedEarly(simulation.status) && last.round > simulation.progress.round;
  return partly ? stoppedText(simulation, results) : `After round ${last.round} of ${rounds}`;
}

const firstShown: Record<Subject, string> = {
  support: "After the first answers",
  sentiment: "After the first answers",
  agreement: "After the first answers",
  tone: "After the first answers",
  segments: "After the first answers",
  decisions: "After the first answers",
  trust: "After the first answers",
  opinion: "After round 1",
  voices: "After round 1",
  posts: "After round 1",
  activity: "After round 1",
  changed: "After round 1",
  themes: "When the run finishes",
  report: "When the run finishes",
  run: "After the first answers",
};

/** Why there is nothing on a subject: when it will not be, or what kept it from having something. */
export function reasonFor(kind: Subject, simulation: Simulation, results: Results | null): string {
  if (simulation.status === "running") return firstShown[kind];
  const missing = results?.reliability.warnings.find((warning) => warning.kind === "missingAnalysis");
  if (kind === "themes" && missing) return "The model returned no usable themes";
  if (kind === "report" && missing) return "The model returned no usable report";
  if (kind === "changed" && results && simulation.config.rounds > 0 && results.opinion.length > 1) return "Nobody gave two clear views";
  if (kind === "tone" && results) return nobodyFelt;
  if (kind === "posts" && results && results.engagement.rounds.length > 0) return "No replies or reactions";
  if (simulation.config.rounds === 0) return "No discussion";
  if (simulation.status === "completed") return "Nothing to count";
  return stoppedText(simulation, results);
}
