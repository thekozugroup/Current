import { cleanup, computed, effect, signal, untracked } from "nsh";
import { Application, currentWindow } from "nsh/desktop";
import { request } from "../api/client";
import type { SimulationSummary } from "../api/types";
import { simulations } from "./library";

/** The way on from a question about leaving the app: `go` leaves, `stay` does not. One of them is always called. */
export interface WayOut {
  go: () => void;
  stay: () => void;
}

/** Something that would be lost if the app went away now. `ask` puts the question to the person. */
export interface QuitGuard {
  holds: () => boolean;
  ask: (way: WayOut) => void;
}

const guards = signal<readonly QuitGuard[]>([]);

/** Asks `guard` before the window closes or the app quits, until the function it returns is called. */
export function guardQuit(guard: QuitGuard): () => void {
  guards.set([...untracked(guards), guard]);
  return () => guards.set(untracked(guards).filter((one) => one !== guard));
}

/** The simulations that are running. */
export const running = computed<SimulationSummary[]>(() => simulations().filter((one) => one.status === "running"));

/** What the person is asked about the runs that end with the app, and how far that is. */
export interface Question {
  way: WayOut;
  /** Ids of the simulations it is about. */
  runs: readonly string[];
  /**
   * Those of them that are over while their end is not saved. After quitting they count as cut off: the next start
   * lists them as failed, with their answers.
   */
  over: readonly string[];
  /** `late`: these runs were stopped and have not kept their end in time. */
  step: "asking" | "stopping" | "late";
}

const question = signal<Question | null>(null);
/** The question whether to quit while something is running, or `null`. */
export const quitQuestion = (): Question | null => question();

/** Settles the question. To go on stops the runs first, and asks once more about any that do not end in time. */
export async function answerQuit(how: "go" | "stay"): Promise<void> {
  const asked = untracked(question);
  if (asked === null || asked.step === "stopping") return;
  const { way, runs, over, step } = asked;
  if (how === "go" && step === "asking") {
    question.set({ way, runs, over, step: "stopping" });
    const left = await request("app/runs/stop").then(({ stillRunning }) => stillRunning, () => runs);
    // What an end that is not saved costs was said before.
    const late = left.filter((id) => !over.includes(id));
    if (late.length > 0) return void question.set({ way, runs: late, over: [], step: "late" });
  }
  question.set(null);
  way[how]();
}

/** The runs that end with the app. Those of the MCP server go on without it. */
async function ownRuns(): Promise<readonly string[]> {
  const going = untracked(running).map(({ id }) => id);
  if (going.length === 0) return going;
  // Asking about too many runs is safer than losing one.
  return request("app/info").then(({ ownRuns: own }) => own ?? going, () => going);
}

/** The runs are asked about last, as a guard's own answer may start one. */
async function leave(finish: () => void, stay: () => void, asked: readonly QuitGuard[] = []): Promise<void> {
  const next = untracked(guards).find((guard) => !asked.includes(guard) && guard.holds());
  if (next) return next.ask({ go: () => void leave(finish, stay, [...asked, next]), stay });
  const runs = await ownRuns();
  if (runs.length === 0) return finish();
  // While the question is on screen, asking to quit again changes nothing.
  if (untracked(question) !== null) return;
  // A run belongs to the app, not to its window. Without the app there is nothing left to do it.
  const over = untracked(running).filter(({ id, endUnsaved }) => endUnsaved && runs.includes(id)).map(({ id }) => id);
  question.set({ way: { go: () => Application.quit(), stay }, runs, over, step: "asking" });
}

/** Asks before the window closes or the app quits while something would be lost. Belongs to the window's component. */
export function watchQuitting(): void {
  const window = currentWindow();
  const holds = computed(() => running().length > 0 || guards().some((guard) => guard.holds()));
  cleanup(window.on("closePress", () => {
    if (untracked(holds)) void leave(() => window.close(), () => {});
  }));
  // Logging out and shutting down ask nothing and leave the app a moment. It is enough for most runs to keep their end.
  cleanup(Application.on("quit", () => {
    if (untracked(running).length > 0) void request("app/runs/stop").catch(() => {});
  }));
  effect(() => {
    const ask = holds();
    window.set({ closeOnPress: !ask });
    if (!ask) return;
    cleanup(Application.on("quitRequest", () => void leave(() => Application.quit(), () => Application.cancelQuitRequest())));
  });
}
