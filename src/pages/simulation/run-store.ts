import { batch, cleanup, effect, signal, untracked } from "nsh";
import { type ApiError, normalizeError, request } from "../../api/client";
import type { Graph, Results, RunState, Simulation } from "../../api/types";
import { simulations } from "../../state/library";

/** How long after an answer the progress of a run is asked for again, in milliseconds. */
const POLL_INTERVAL = 1_000;

/** What the inspector lists: everything said at the selected point, or one theme's posts of the whole run. */
export type ThemeFilter = string | null;

/** One simulation as the page shows it, kept up to date while it runs. */
export interface RunStore {
  id: string;
  /** The setup and where the run stands, or `null` until it has arrived. */
  simulation: () => Simulation | null;
  /** `null` until the first answers are in. */
  results: () => Results | null;
  graph: () => Graph | null;
  /** How many model calls the run takes in all, as far as can be told beforehand. */
  plannedCalls: () => number | null;
  /** Why the page could not be read. */
  error: () => ApiError | null;
  reload: () => void;
  /** Reads the graph and keeps it up to date from now on. */
  needGraph: () => void;

  /** The point of the run on screen, an index into the graph's frames. */
  frame: () => number;
  selectFrame: (index: number) => void;
  person: () => string | null;
  selectPerson: (agentId: string | null) => void;
  theme: () => ThemeFilter;
  selectTheme: (theme: ThemeFilter) => void;
}

const openRun = signal<RunState | null>(null);
/** Where the run on screen stands, a step ahead of the lists. */
export const liveRun = (): RunState | null => openRun();

/**
 * Reads simulation `id`, and while it runs follows it: its progress once a second, its results and graph
 * when it reaches another round or phase. Ends with the component that calls it.
 */
export function createRunStore(id: string): RunStore {
  const simulation = signal<Simulation | null>(null);
  const results = signal<Results | null>(null);
  const graph = signal<Graph | null>(null);
  const plannedCalls = signal<number | null>(null);
  const error = signal<ApiError | null>(null);
  const pickedFrame = signal<number | null>(null);
  const person = signal<string | null>(null);
  const theme = signal<ThemeFilter>(null);

  let closed = false;
  let graphNeeded = false;
  let timer: number | undefined;
  /** The read whose answers count. A later one makes the answers of those before it stale. */
  let current = 0;

  const step = ({ status, progress }: Pick<RunState, "status" | "progress">): string =>
    `${status}/${progress.phase}/${progress.round}`;

  const place = (state: RunState): void => {
    openRun.set(state);
    const known = simulation();
    if (known) {
      simulation.set({ ...known, status: state.status, progress: state.progress, usage: state.usage, error: state.error, remoteText: state.remoteText });
    }
  };

  const follow = (read: number): void => {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        const state = await request("simulations/progress", { id });
        if (closed || read !== current) return;
        const known = simulation();
        if (known && step(state) === step(known)) {
          place(state);
          follow(read);
        } else {
          await readAll();
        }
      } catch {
        // One answer that did not come is no reason to stop following. What is on screen stays.
        if (!closed && read === current) follow(read);
      }
    }, POLL_INTERVAL);
  };

  async function readAll(): Promise<void> {
    const read = ++current;
    try {
      const [nextSimulation, nextResults, nextGraph] = await Promise.all([
        request("simulations/get", { id }),
        request("simulations/results", { id }),
        graphNeeded ? request("simulations/graph", { id }) : null,
      ]);
      if (closed || read !== current) return;
      const { status, progress, usage, headline, remoteText, revision } = nextSimulation;
      batch(() => {
        simulation.set(nextSimulation);
        results.set(nextResults);
        if (nextGraph) graph.set(nextGraph);
        openRun.set({ id, status, progress, usage, headline, error: nextSimulation.error, remoteText, revision });
        error.set(null);
      });
      if (status === "running") follow(read);
      if (status !== "draft" && !nextSimulation.sample && plannedCalls() === null) {
        const estimate = await request("simulations/estimate", { id, config: nextSimulation.config });
        if (!closed) plannedCalls.set(estimate.calls);
      }
    } catch (reason) {
      if (closed || read !== current) return;
      if (simulation() === null) error.set(normalizeError(reason));
      else if (simulation()?.status === "running") follow(read);
    }
  }

  void untracked(readAll);
  // The lists tell when something else started, stopped or changed this simulation.
  let listed: string | null = null;
  effect(() => {
    const summary = simulations().find((one) => one.id === id);
    if (!summary) return;
    // A draft also changes when its setup is saved. A run is followed by itself.
    const saved = summary.status === "draft" ? summary.updatedAt : "";
    const version = [summary.status, summary.startedAt, summary.finishedAt, saved].join("/");
    const changed = listed !== null && listed !== version;
    listed = version;
    if (changed) setTimeout(() => void (closed ? undefined : readAll()), 0);
  });
  cleanup(() => {
    closed = true;
    clearTimeout(timer);
    // The cleanup may run while a page is being drawn, where writing a signal is not allowed.
    setTimeout(() => {
      if (untracked(openRun)?.id === id) openRun.set(null);
    }, 0);
  });

  const lastFrame = (): number => (graph()?.frames.length ?? 0) - 1;
  return {
    id,
    simulation,
    results,
    graph,
    plannedCalls,
    error,
    reload: () => void readAll(),
    needGraph: () => {
      if (graphNeeded) return;
      graphNeeded = true;
      void untracked(readAll);
    },
    frame: () => Math.max(0, Math.min(pickedFrame() ?? lastFrame(), lastFrame())),
    // Choosing the newest point goes back to following the run.
    selectFrame: (index) => pickedFrame.set(index >= lastFrame() ? null : Math.max(0, index)),
    person,
    selectPerson: (agentId) => person.set(agentId),
    theme,
    selectTheme: (next) => theme.set(next),
  };
}
