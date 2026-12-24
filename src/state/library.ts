import { batch, computed, effect, lifecycle, signal, untracked } from "nsh";
import { type ApiError, normalizeError, request } from "../api/client";
import type { Deleted, SampleLoaded, Simulation, SimulationSummary, Space } from "../api/types";
import { createInOrder } from "./answers";
import { expandSpace } from "./preferences";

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
export const noSpaces = computed(() => loadState() === "ready" && spaceList().length === 0);

export const simulationsIn = (spaceId: string): SimulationSummary[] =>
  simulationList().filter((s) => s.spaceId === spaceId);

/** How often the lists are read, in milliseconds: the MCP server adds and runs simulations too. */
const RUNNING_INTERVAL = 2_000;
const IDLE_INTERVAL = 10_000;
let nextRead: number | undefined;
/** The state of the lists on screen, by the engine's name for it. It answers with what changed since. */
let version: string | null = null;
const inOrder = createInOrder();

/** Whether any of the app can be seen. What nobody sees is not read again until somebody does, unless a run may end. */
const inView = (): boolean => untracked(lifecycle) !== "background";

function scheduleRead(running: boolean): void {
  clearTimeout(nextRead);
  if (!inView() && !running) return;
  nextRead = setTimeout(() => {
    if (inView() || running) void refreshLibrary();
  }, running ? RUNNING_INTERVAL : IDLE_INTERVAL);
}

/** The list with changed and new simulations put in, newest first. Those that did not change stay the same objects. */
function withChanges(list: SimulationSummary[], changed: SimulationSummary[]): SimulationSummary[] {
  const next = new Map(changed.map((one) => [one.id, one]));
  const kept = list.map((one) => {
    const newer = next.get(one.id) ?? one;
    next.delete(one.id);
    return newer;
  });
  return [...next.values(), ...kept].sort((a, b) => (a.createdAt < b.createdAt ? 1 : a.createdAt > b.createdAt ? -1 : 0));
}

/** Reads what changed in the lists, and goes on reading from time to time while the app is in view. */
export const refreshLibrary = (): Promise<void> =>
  inOrder(
    () => request("library/read", { since: version }),
    (read) => {
      batch(() => {
        if (read.spaces !== null) spaceList.set(read.spaces);
        if (read.whole) simulationList.set(read.simulations);
        else if (read.simulations.length > 0) simulationList.set(withChanges(untracked(simulationList), read.simulations));
        loadState.set("ready");
        readError.set(null);
      });
      version = read.version;
      scheduleRead(untracked(simulationList).some((s) => s.status === "running"));
    },
    (error) => {
      batch(() => {
        readError.set(error);
        if (loadState() === "loading") loadState.set("failed");
      });
      // A run goes on also while the lists cannot be read.
      scheduleRead(simulationList().some((s) => s.status === "running"));
    },
  );

/** Reads the lists now, and at once whenever the app comes back to the front or into view. */
export function watchLibrary(): void {
  void refreshLibrary();
  let before = untracked(lifecycle);
  effect(() => {
    const now = lifecycle();
    if (now !== before && (now === "active" || before === "background")) void refreshLibrary();
    before = now;
  });
}

/** Shows why something the person asked for failed. */
export const reportError = (error: ApiError): void => changeError.set(error);

/** Waits for a change that was sent, then reads the lists again. Resolves with `null` when it failed, which `libraryError` tells. */
export async function change<T>(sent: Promise<T>): Promise<T | null> {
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
/** Changes what a space says of itself. An empty text removes it. */
export const describeSpace = (id: string, description: string): Promise<Space | null> =>
  change(request("spaces/update", { id, description }));
export const deleteSpace = (id: string): Promise<Deleted | null> => change(request("spaces/delete", { id }));
export const renameSimulation = (id: string, name: string): Promise<Simulation | null> =>
  change(request("simulations/update", { id, name }));
/** Moves a simulation and opens the space it goes to in the sidebar, so that it does not go out of sight. */
export async function moveSimulation(id: string, spaceId: string): Promise<Simulation | null> {
  const moved = await change(request("simulations/update", { id, spaceId }));
  if (moved) expandSpace(spaceId);
  return moved;
}
export const duplicateSimulation = (id: string): Promise<Simulation | null> =>
  change(request("simulations/duplicate", { id }));
export const deleteSimulation = (id: string): Promise<Deleted | null> => change(request("simulations/delete", { id }));
export const loadSample = (): Promise<SampleLoaded | null> => change(request("app/sample/load"));
