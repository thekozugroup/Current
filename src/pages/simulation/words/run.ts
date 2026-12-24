/** Where a run stands, and why something of it is missing. */
import type { Results, Simulation } from "../../../api/types";
import { providers } from "../../../state/providers";
import { plain, whole } from "../../../ui";
import { endedEarly, nobodyFelt } from "../../../viz/format";
import type { Subject } from "./subject";

/** Where the numbers and the report of the example come from. */
export const sampleOrigin = "Example data, written by hand";
/** What an example has in place of a model. */
export const sampleModel = "Example data, no model used";

/** The name of the endpoint a simulation is set to use, or `null` when it was removed from Settings. */
export const endpointOf = ({ config }: Simulation): string | null =>
  providers().find((provider) => provider.id === config.providerId)?.name ?? null;
/** A line of the facts about a run, or none while its number is not known. */
export const ifCounted = (name: string, count: number | null): [string, string][] => (count === null ? [] : [[name, whole(count)]]);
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

/** The same in full, as every place says it: "Stopped after round 4 of 6", or "Failed" for a run that nobody stopped. */
export function stoppedText(simulation: Simulation, results: Results | null): string {
  const where = stoppedAt(simulation, results);
  const { rounds } = simulation.config;
  const ended = simulation.status === "failed" ? "Failed" : "Stopped";
  if (where) return `${ended} ${where} of ${rounds}`;
  return rounds === 0 ? `${ended} during the first answers` : `${ended} before round 1 ended`;
}

const MINUTE = 60_000;
/** A time as exactly as it can be known beforehand: in minutes, then in fives of them, then in half hours. */
function roughly(ms: number): string {
  const minutes = ms / MINUTE;
  if (minutes < 0.75) return "Less than a minute";
  if (minutes < 9.5) return `About ${Math.round(minutes)} min`;
  if (minutes < 57.5) return `About ${Math.round(minutes / 5) * 5} min`;
  return `About ${plain(Math.round(minutes / 30) / 2)} h`;
}

/** How long a run goes on, from the time its calls have taken, or `null` while that cannot be told. */
export function timeLeft({ progress, usage }: Simulation, plannedCalls: number | null): string | null {
  if (plannedCalls === null || usage.calls === 0 || usage.durationMs === 0) return null;
  const whole = (usage.durationMs / usage.calls) * Math.max(plannedCalls, usage.calls);
  return `${roughly(whole * (1 - progress.fraction))} left`;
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

/** The same in at most three words. The page says over its numbers how the run stands. */
export function asOfInShort({ status, config }: Simulation, results: Results | null): string | undefined {
  const last = results?.opinion.at(-1);
  if (status === "completed" || !last) return undefined;
  if (last.stage === "final") return "Final poll";
  return last.stage === "round" ? `Round ${last.round} of ${config.rounds}` : "First answers only";
}

/** When there is something that only a whole run has. */
const whenFinished = "When the run finishes";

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
  themes: whenFinished,
  report: whenFinished,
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
  if (simulation.config.rounds === 0 && !endedEarly(simulation.status)) return "No discussion";
  if (simulation.status === "completed") return "Nothing to count";
  return stoppedText(simulation, results);
}
