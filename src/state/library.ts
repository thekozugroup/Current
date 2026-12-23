import { batch, computed, effect, lifecycle, signal } from "nsh";
import { type ApiError, normalizeError, request } from "../api/client";
import type { Deleted, SampleLoaded, Simulation, SimulationSummary, Space } from "../api/types";

const spaceList = signal<Space[]>([]);
const simulationList = signal<SimulationSummary[]>([]);
const loadState = signal<"loading" | "ready" | "failed">("loading");
const readError = signal<ApiError | null>(null);
const changeError = signal<ApiError | null>(null);

export const spaces = (): Space[] => spaceList();
export const simulations = (): SimulationSummary[] => simulationList();

/** Whether the lists have arrived. */
export const libraryState = (): "loading" | "ready" | "failed" => loadState();

/** Why the last change or read failed, until the next one of its kind succeeds or it is dismissed. */
export const libraryError = (): ApiError | null => changeError() ?? readError();
/** Whether `libraryError` is about reading the lists, which reading them again can fix. */
export const isReadError = (): boolean => changeError() === null && readError() !== null;
export const dismissError = (): void =>
  batch(() => {
    readError.set(null);
    changeError.set(null);
  });

/** No spaces: what a first run shows. */
export const isEmpty = computed(() => loadState() === "ready" && spaceList().length === 0);

export const simulationsIn = (spaceId: string): SimulationSummary[] =>
  simulationList().filter((s) => s.spaceId === spaceId);

/** How often the lists are read while something runs. */
const RUNNING_INTERVAL = 1000;
let nextRead: number | undefined;

/** Reads every space and simulation again, and goes on reading while one of them runs. */
export async function refreshLibrary(): Promise<void> {
  try {
    const [nextSpaces, nextSimulations] = await Promise.all([
      request("spaces/list"),
      request("simulations/list"),
    ]);
    batch(() => {
      spaceList.set(nextSpaces);
      simulationList.set(nextSimulations);
      loadState.set("ready");
      readError.set(null);
    });
    clearTimeout(nextRead);
    if (nextSimulations.some((s) => s.status === "running")) {
      nextRead = setTimeout(() => void refreshLibrary(), RUNNING_INTERVAL);
    }
  } catch (reason) {
    batch(() => {
      readError.set(normalizeError(reason));
      if (loadState() === "loading") loadState.set("failed");
    });
  }
}

/** Reads the lists now and whenever the app comes back to the front, as the MCP server changes them too. */
export function watchLibrary(): void {
  void refreshLibrary();
  let away = false;
  effect(() => {
    const active = lifecycle() === "active";
    if (active && away) void refreshLibrary();
    away = !active;
  });
}

/** Waits for a change that was sent, then reads the lists again. Resolves with `null` when it failed, which `libraryError` tells. */
async function change<T>(sent: Promise<T>): Promise<T | null> {
  try {
    const answer = await sent;
    changeError.set(null);
    await refreshLibrary();
    return answer;
  } catch (reason) {
    changeError.set(normalizeError(reason));
    return null;
  }
}

export const createSpace = (name: string): Promise<Space | null> => change(request("spaces/create", { name }));
export const renameSpace = (id: string, name: string): Promise<Space | null> => change(request("spaces/update", { id, name }));
export const deleteSpace = (id: string): Promise<Deleted | null> => change(request("spaces/delete", { id }));
export const renameSimulation = (id: string, name: string): Promise<Simulation | null> =>
  change(request("simulations/update", { id, name }));
export const duplicateSimulation = (id: string): Promise<Simulation | null> =>
  change(request("simulations/duplicate", { id }));
export const deleteSimulation = (id: string): Promise<Deleted | null> => change(request("simulations/delete", { id }));
export const loadSample = (): Promise<SampleLoaded | null> => change(request("app/sample/load"));
