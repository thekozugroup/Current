import { effect, lifecycle, signal, untracked } from "nsh";
import { allowNotifications, notify, onNotificationPress } from "../api/native";
import type { SimulationStatus, SimulationSummary } from "../api/types";
import { simulations } from "./library";
import { unseenRuns } from "./preferences";
import { currentSimulation, openSimulation, route } from "./router";

/** What the sidebar and screen readers call a run that ended while its page was not open, or `null` for one that was seen. */
export function unseenNote({ id, status }: Pick<SimulationSummary, "id" | "status">): string | null {
  if (!unseenRuns.get().includes(id)) return null;
  if (status === "completed") return "New results";
  return status === "failed" ? "Failed, not opened yet" : null;
}

/** Whether the person has the page of this simulation in front of them. */
const inFront = (id: string): boolean => lifecycle() === "active" && currentSimulation()?.id === id;

const endings: Partial<Record<SimulationStatus, string>> = { completed: "is finished", failed: "has failed", cancelled: "was stopped" };
const news = signal("");
/** Which run has just ended, for those who do not see its row change. Empty while a run's own Overview says it. */
export const runNews = (): string => news();

/** Whether the page that says itself how this run ended is on screen. */
function saysItself(id: string): boolean {
  const now = route();
  return now.page === "simulation" && now.simulationId === id && now.tab === "overview";
}

/** Tells screen readers of the runs that are over since the last look, and clears what was said once another one goes. */
function tellEnds(all: readonly SimulationSummary[], ongoing: ReadonlySet<string>): void {
  const over = all.filter(({ id, status }) => ongoing.has(id) && status !== "running" && !saysItself(id));
  const begun = all.some(({ id, status }) => status === "running" && !ongoing.has(id));
  if (over.length === 0 && !begun) return;
  const words = over.map(({ name, status }) => `The run of “${name}” ${endings[status] ?? "is over"}`);
  queueMicrotask(() => news.set(words.join(". ")));
}

/**
 * Keeps track of the runs that end while nobody looks at them: a mark on their row until their page is opened, and a
 * notification while the app is not in front. A run somebody stopped is no news.
 */
export function watchFinishedRuns(): void {
  let ongoing = new Set<string>();
  let asked = false;
  effect(() => {
    const all = simulations();
    const ended = all.filter(({ id, status }) => ongoing.has(id) && (status === "completed" || status === "failed"));
    untracked(() => tellEnds(all, ongoing));
    ongoing = new Set(all.filter(({ status }) => status === "running").map(({ id }) => id));
    if (!asked && ongoing.size > 0 && untracked(lifecycle) === "active") {
      // Once a run is going, the person sees what the question is for. The system asks it only the first time.
      asked = true;
      void allowNotifications();
    }
    const missed = untracked(() => ended.filter(({ id }) => !inFront(id)));
    if (missed.length === 0) return;
    const away = untracked(lifecycle) !== "active";
    queueMicrotask(() => {
      const known = new Set(all.map(({ id }) => id));
      unseenRuns.set([...new Set([...unseenRuns.get().filter((id) => known.has(id)), ...missed.map(({ id }) => id)])]);
      if (!away) return;
      for (const { id, name, status } of missed) {
        void notify({ id, title: name, body: status === "completed" ? "The run is finished." : "The run failed." });
      }
    });
  });
  effect(() => {
    const seen = currentSimulation()?.id;
    if (seen === undefined || !inFront(seen) || !unseenRuns.get().includes(seen)) return;
    queueMicrotask(() => unseenRuns.set(unseenRuns.get().filter((id) => id !== seen)));
  });
  onNotificationPress(openSimulation);
}
