import type { SimulationSummary } from "./types";

/** Whether a run is still going. One whose end is not saved yet has the status of a run, but is over: there is nothing to stop or to follow. */
export const isGoing = ({ status, endUnsaved }: { status: SimulationSummary["status"]; endUnsaved?: boolean }): boolean =>
  status === "running" && !endUnsaved;
