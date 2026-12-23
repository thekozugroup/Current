import { type ApiError, normalizeError, request } from "../api/client";
import { saveTextFile } from "../api/native";
import type { ExportFormat, RunState, SimulationStatus, SimulationSummary } from "../api/types";
import { change, duplicateSimulation, reportError } from "./library";
import { openSimulation } from "./router";

/** What can be done with a simulation in each status. The menu bar, the menus and the toolbar agree on it. */
export const canRun = (status: SimulationStatus): boolean =>
  status === "draft" || status === "failed" || status === "cancelled";
export const canStop = (status: SimulationStatus): boolean => status === "running";
export const canExport = (simulation: Pick<SimulationSummary, "status" | "headline">): boolean =>
  simulation.status !== "running" && simulation.headline !== null;

/** Starts a saved simulation. Resolves with `null` when it did not start, which `libraryError` tells. */
export const runSimulation = (id: string): Promise<RunState | null> => change(request("simulations/run", { id }));

/** Asks a run to stop. What it collected is kept. */
export const stopSimulation = (id: string): Promise<RunState | null> => change(request("simulations/cancel", { id }));

/** Copies a simulation's setup into a new draft and shows it. */
export async function duplicateAndOpen(id: string): Promise<void> {
  const copy = await duplicateSimulation(id);
  if (copy) openSimulation(copy.id);
}

const fileKinds: Record<ExportFormat, string> = { markdown: "Markdown", json: "JSON" };

/** Saves a simulation's report or data where the person chooses. Resolves with the path, or `null`. */
export async function exportSimulation(id: string, format: ExportFormat): Promise<string | null> {
  try {
    const file = await request("simulations/export", { id, format });
    return await saveTextFile({ fileName: file.fileName, text: file.content, kind: fileKinds[format] });
  } catch (reason) {
    const error: ApiError = normalizeError(reason);
    reportError(error);
    return null;
  }
}
