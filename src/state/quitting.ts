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

/** How long the app waits for its runs to end once it was told to quit, and how often it looks, in milliseconds. */
const LONGEST_STOP = 3_000;
const LOOK_AGAIN = 100;

/**
 * Stops every run and waits until each has kept what it collected. An endpoint that takes its time holds the app up
 * for `LONGEST_STOP` at most: the next launch finds such a run and marks it as stopped.
 */
export async function stopEveryRun(): Promise<void> {
  const stops = untracked(running).map(({ id }) => request("simulations/cancel", { id }));
  await Promise.allSettled(stops);
  const patience = Date.now() + LONGEST_STOP;
  while (Date.now() < patience) {
    const left = await request("simulations/list").catch(() => []);
    if (!left.some((one) => one.status === "running")) return;
    await new Promise((resume) => setTimeout(resume, LOOK_AGAIN));
  }
}

const question = signal<WayOut | null>(null);
/** The question whether to quit while something is running, or `null`. */
export const quitQuestion = (): WayOut | null => question();
/** Settles that question. */
export function answerQuit(how: "go" | "stay"): void {
  const way = question();
  question.set(null);
  way?.[how]();
}

/** The runs are asked about last, as a guard's own answer may start one. */
function leave(finish: () => void, stay: () => void, asked: readonly QuitGuard[] = []): void {
  const next = untracked(guards).find((guard) => !asked.includes(guard) && guard.holds());
  if (next) return next.ask({ go: () => leave(finish, stay, [...asked, next]), stay });
  if (untracked(running).length === 0) return finish();
  // A run belongs to the app, not to its window. Without the app there is nothing left to do it.
  question.set({ go: () => void stopEveryRun().then(() => Application.quit()), stay });
}

/** Asks before the window closes or the app quits while something would be lost. Belongs to the window's component. */
export function watchQuitting(): void {
  const window = currentWindow();
  const holds = computed(() => running().length > 0 || guards().some((guard) => guard.holds()));
  cleanup(window.on("closePress", () => {
    if (untracked(holds)) leave(() => window.close(), () => {});
  }));
  effect(() => {
    const ask = holds();
    window.set({ closeOnPress: !ask });
    if (!ask) return;
    cleanup(Application.on("quitRequest", () => leave(() => Application.quit(), () => Application.cancelQuitRequest())));
  });
}
