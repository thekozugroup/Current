import { batch, cleanup, effect, signal, untracked } from "nsh";
import { type ApiError, request } from "../../api/client";
import type { Graph, Results, RunState, Simulation } from "../../api/types";
import { createNewest } from "../../state/answers";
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
  /** Reads the graph and keeps it up to date while the component that calls this is there. It is by far the largest answer. */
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

/** The part of a simulation that is where its run stands. A field that `RunState` gets has to be here too, as none may be left out. */
const stateOf = ({ id, status, revision, progress, usage, headline, endUnsaved, error, errorReason, remoteText }: Simulation): {
  [Field in keyof Required<RunState>]: RunState[Field];
} => ({ id, status, revision, progress, usage, headline, endUnsaved, error, errorReason, remoteText });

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
  /** How many components show the graph. */
  let graphShown = 0;
  /** The step of the run that the graph was read at. */
  let graphStep: string | null = null;
  let timer: number | undefined;
  const newest = createNewest();
  const newestEstimate = createNewest();

  /** Where a run stands. Its last answers can come together with an end that is not saved, in the same phase and round. */
  const step = ({ status, progress, endUnsaved }: Pick<RunState, "status" | "progress" | "endUnsaved">): string =>
    `${status}/${progress.phase}/${progress.round}/${endUnsaved ? "over" : ""}`;

  const place = (state: RunState): void => {
    openRun.set(state);
    const known = simulation();
    if (known) {
      simulation.set({ ...known, ...state });
    }
  };

  /** Asks for the progress in a while, and for everything once the run has come to another step. */
  const follow = (): void => {
    clearTimeout(timer);
    timer = setTimeout(
      () =>
        void newest(
          () => request("simulations/progress", { id }),
          (state) => {
            const known = simulation();
            if (!known || step(state) !== step(known)) return readAll();
            place(state);
            follow();
          },
          // One answer that did not come is no reason to stop following. What is on screen stays.
          follow,
        ),
      POLL_INTERVAL,
    );
  };

  /** Reads the graph, or only what came since the one on screen, as points that are there do not change. */
  const readGraph = async (): Promise<Graph> => {
    const known = untracked(graph);
    if (!known?.run) return request("simulations/graph", { id });
    const next = await request("simulations/graph", { id, run: known.run, after: known.frames.length });
    // It is a whole graph where the simulation ran again.
    return next.after ? { ...known, frames: [...known.frames, ...next.frames], frameCount: next.frameCount } : next;
  };

  const estimate = ({ status, sample, config }: Simulation): void => {
    if (status === "draft" || sample || plannedCalls() !== null) return;
    void newestEstimate(
      () => request("simulations/estimate", { id, config }),
      ({ calls }) => plannedCalls.set(calls),
      // The page does without it, and the next read asks again.
      () => {},
    );
  };

  function readAll(): void {
    // The progress of a moment later must not take the place of this.
    clearTimeout(timer);
    const withGraph = graphShown > 0;
    void newest(
      () =>
        Promise.all([
          request("simulations/get", { id }),
          request("simulations/results", { id }),
          withGraph ? readGraph() : null,
        ]),
      ([nextSimulation, nextResults, nextGraph]) => {
        batch(() => {
          simulation.set(nextSimulation);
          results.set(nextResults);
          if (nextGraph) {
            graph.set(nextGraph);
            graphStep = step(nextSimulation);
          }
          openRun.set(stateOf(nextSimulation));
          error.set(null);
        });
        if (nextSimulation.status === "running") follow();
        estimate(nextSimulation);
      },
      (failure) => {
        if (simulation() === null) error.set(failure);
        else if (simulation()?.status === "running") follow();
      },
    );
  }

  untracked(readAll);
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
    if (changed) setTimeout(() => {
      if (!closed) readAll();
    }, 0);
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
    reload: readAll,
    needGraph: () => {
      graphShown++;
      cleanup(() => graphShown--);
      const known = untracked(simulation);
      // Where another component shows it, it is up to date or on its way.
      if (graphShown > 1) return;
      if (known === null || step(known) !== graphStep) untracked(readAll);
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
