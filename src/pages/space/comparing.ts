/** Which two simulations of a space are compared, and the way there from any of them. */
import { signal } from "nsh";
import type { SimulationSummary } from "../../api/types";
import { simulations, simulationsIn } from "../../state/library";
import { openSpace } from "../../state/router";

/** The simulations of a comparison: what came before a change, and what it led to. */
export interface Pair {
  from: string;
  to: string;
}

type Finished = Pick<SimulationSummary, "id" | "finishedAt" | "copiedFrom" | "headline">;

/** The finished simulations of a space, which are all that can be compared. */
export const comparable = (spaceId: string): SimulationSummary[] =>
  simulationsIn(spaceId).filter(({ status }) => status === "completed");

const newestFirst = (runs: readonly Finished[]): Finished[] =>
  [...runs].sort((a, b) => (b.finishedAt ?? "").localeCompare(a.finishedAt ?? ""));

/** Those whose result can be used, or is not known to be one that must not be. All of them where there is none. */
function usableOf(runs: readonly Finished[]): readonly Finished[] {
  const usable = runs.filter(({ headline }) => !headline?.unusable);
  return usable.length > 0 ? usable : runs;
}

const isCopyOf = (copy: Finished, original: Finished): boolean => copy.copiedFrom?.id === original.id;

/**
 * A simulation with what it is best compared with: the one it was copied from, else its newest copy, else the newest
 * other one. One whose result must not be used is taken only when there is no other. What came first is first: an
 * original before its copy, and otherwise the older of the two.
 */
export function pairOf(id: string, finished: readonly Finished[]): Pair | null {
  const own = finished.find((one) => one.id === id);
  if (!own) return null;
  const others = newestFirst(usableOf(finished.filter((one) => one.id !== id)));
  const original = others.find((one) => isCopyOf(own, one));
  if (original) return { from: original.id, to: id };
  const copy = others.find((one) => isCopyOf(one, own));
  if (copy) return { from: id, to: copy.id };
  const [to, from] = newestFirst([own, ...others.slice(0, 1)]);
  return to && from ? { from: from.id, to: to.id } : null;
}

/** The newest whose result can be used with what it is best compared with. */
export function latestPair(finished: readonly Finished[]): Pair | null {
  const [newest] = newestFirst(usableOf(finished));
  return newest ? pairOf(newest.id, finished) : null;
}

/** What the person chose in each space, kept while they look at one of the two. */
const chosen = signal<Readonly<Record<string, Pair>>>({});
/** The space whose comparison somebody asked for and has not seen yet. */
const asked = signal<string | null>(null);

/** The two on screen: what was chosen, as long as both are still there, and the newest with its original or neighbour otherwise. */
export function pairIn(spaceId: string, finished: readonly Finished[]): Pair | null {
  const own = chosen()[spaceId];
  const isThere = (id: string) => finished.some((one) => one.id === id);
  return own && isThere(own.from) && isThere(own.to) ? own : latestPair(finished);
}

export const choosePair = (spaceId: string, pair: Pair): void => chosen.set({ ...chosen(), [spaceId]: pair });

/** Whether somebody asked for this space's comparison and has not seen it yet. */
export const isAsked = (spaceId: string): boolean => asked() === spaceId;
export const setSeen = (): void => asked.set(null);

/** Whether a simulation has a finished one beside it to compare it with. */
export const canCompare = ({ id, spaceId }: Pick<SimulationSummary, "id" | "spaceId">): boolean =>
  pairOf(id, comparable(spaceId)) !== null;

/** Shows a finished simulation beside the one it is best compared with, on the page of its space. */
export function openComparison(simulationId: string): void {
  const spaceId = simulations().find(({ id }) => id === simulationId)?.spaceId;
  const pair = spaceId && pairOf(simulationId, comparable(spaceId));
  if (!pair) return;
  choosePair(spaceId, pair);
  asked.set(spaceId);
  openSpace(spaceId);
}
