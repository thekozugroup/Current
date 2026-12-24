import { platform } from "nsh";
import { normalizeError, request } from "../api/client";
import { saveTextFile, showInFileManager } from "../api/native";
import { isGoing } from "../api/status";
import type { ExportFormat, RunState, SimulationStatus, SimulationSummary } from "../api/types";
import { askFor } from "./arrival";
import { showFootMessage } from "./foot-message";
import { change, duplicateSimulation, reportError } from "./library";
import { openSimulation } from "./router";

/** What can be done with a simulation in each status. The menu bar, the menus and the toolbar agree on it. */
export const canRun = (status: SimulationStatus): boolean =>
  status === "draft" || status === "failed" || status === "cancelled";
export const canStop = isGoing;
export const canExport = (simulation: Pick<SimulationSummary, "status" | "headline">): boolean =>
  simulation.status !== "running" && simulation.headline !== null;

/** Starts a saved simulation. Resolves with `null` when it did not start, which `libraryError` tells. */
export const runSimulation = (id: string): Promise<RunState | null> => change(request("simulations/run", { id }));

/** What running again costs, in the dialog that asks first. */
export const RUNNING_AGAIN_DELETES = "Running again deletes the last results. To keep them, run a duplicate instead.";

/** Asks a run to stop. What it collected is kept. */
export const stopSimulation = (id: string): Promise<RunState | null> => change(request("simulations/cancel", { id }));

/** Copies a simulation's setup into a new draft and shows it. It is there to be changed, so it takes the focus. */
export async function duplicateAndOpen(id: string): Promise<void> {
  const copy = await duplicateSimulation(id);
  if (!copy) return;
  askFor("page", copy.id);
  openSimulation(copy.id);
}

/** What the menus call the two files. */
export const exportNames: Record<ExportFormat, string> = { markdown: "Report as Markdown…", json: "Data as JSON…" };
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
    showFootMessage({
      message: `Saved as ${path.split(/[\\/]/).at(-1)}`,
      action: { label: showFile, onPress: () => void showInFileManager(path).catch(fail) },
    });
  } catch (reason) {
    fail(reason);
  }
}
