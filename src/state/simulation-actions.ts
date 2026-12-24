import { platform } from "nsh";
import { normalizeError, request } from "../api/client";
import { saveTextFile, showInFileManager } from "../api/native";
import type { ExportFormat, RunState, SimulationStatus, SimulationSummary } from "../api/types";
import { change, duplicateSimulation, reportError } from "./library";
import { showNotice } from "./notices";
import { openSimulation } from "./router";

/** What can be done with a simulation in each status. The menu bar, the menus and the toolbar agree on it. */
export const canRun = (status: SimulationStatus): boolean =>
  status === "draft" || status === "failed" || status === "cancelled";
/** A run whose end is not saved yet still counts as running, but there is nothing left to stop. */
export const canStop = ({ status, endUnsaved }: Pick<SimulationSummary, "status" | "endUnsaved">): boolean => status === "running" && !endUnsaved;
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

const fail = (reason: unknown): void => reportError(normalizeError(reason));

/** What each system calls the program that shows files. */
const showFile = platform.os === "macos" ? "Show in Finder" : platform.os === "windows" ? "Show in Explorer" : "Show in Files";

/** Saves a simulation's report or data where the person chooses, and says where it is. */
export async function exportSimulation(id: string, format: ExportFormat): Promise<void> {
  try {
    const file = await request("simulations/export", { id, format });
    const path = await saveTextFile({ fileName: file.fileName, text: file.content, kind: fileKinds[format] });
    if (path === null) return;
    showNotice({
      message: `Saved as ${path.split(/[\\/]/).at(-1)}`,
      action: { label: showFile, onPress: () => void showInFileManager(path).catch(fail) },
    });
  } catch (reason) {
    fail(reason);
  }
}
