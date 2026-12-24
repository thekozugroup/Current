/** What a simulation is set up without, and so can never show. */
import type { Simulation } from "../../../api/types";
import { inList } from "../../../viz/format";
import type { Topic } from "./subject";

const ordinals = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"];

/** What a subject needs that this simulation does not have, as in "no outcomes", or `null` when it has it. */
export function lackOf({ kind, outcome }: Topic, { config, sample }: Pick<Simulation, "config" | "sample">): string | null {
  switch (kind) {
    case "decisions":
      if (config.outcomes.length === 0) return "no outcomes";
      return outcome !== null && outcome >= config.outcomes.length ? `no ${ordinals[outcome]} outcome` : null;
    case "segments":
      if (config.population.segments.length === 0) return "no segments";
      return config.population.segments.length === 1 ? "only one segment" : null;
    case "changed":
    case "voices":
    case "posts":
    case "activity":
      return config.rounds === 0 ? "no discussion" : null;
    // Nobody checked an example that was written by hand, and it has no run.
    case "trust":
    case "run":
      return sample ? "example data" : null;
    default:
      return null;
  }
}

/** The widgets that are left out and why, in one line: "Not shown: Decisions (no outcomes), Segments (no segments)". */
export function leftOutWidgets(widgets: readonly { name: string; lack: string }[]): string {
  const lacks = [...new Set(widgets.map(({ lack }) => lack))];
  const named = (wanted: string) => inList([...new Set(widgets.filter(({ lack }) => lack === wanted).map(({ name }) => name))]);
  return lacks.length === 0 ? "" : `Not shown: ${lacks.map((lack) => `${named(lack)} (${lack})`).join(", ")}`;
}
