import { computed, signal } from "nsh";
import { simulations, spaces } from "./library";
import { openSpaces } from "./preferences";
import type { SimulationSummary, Space } from "../api/types";

export type SimulationTab = "overview" | "simulation";

/** What the content pane shows. */
export type Route =
  | { page: "home" }
  | { page: "space"; spaceId: string }
  | { page: "simulation"; simulationId: string; tab: SimulationTab }
  /** `spaceId` is the space chosen at first, `null` to let the person choose. */
  | { page: "new-simulation"; spaceId: string | null }
  | { page: "settings" };

const current = signal<Route>({ page: "home" });

/** The page shown now. */
export const route = (): Route => current();

/** Shows `next`. */
export function navigate(next: Route): void {
  current.set(next);
}

/** Shows a simulation, on the tab the last one was on, with its space open in the sidebar. */
export function openSimulation(simulationId: string): void {
  const now = current();
  const spaceId = simulations().find((s) => s.id === simulationId)?.spaceId;
  if (spaceId && !openSpaces.get().includes(spaceId)) openSpaces.set([...openSpaces.get(), spaceId]);
  navigate({ page: "simulation", simulationId, tab: now.page === "simulation" ? now.tab : "overview" });
}

export function openSpace(spaceId: string): void {
  navigate({ page: "space", spaceId });
}

/** Shows the page for a new simulation, in `spaceId` or in the space on screen. */
export function openNewSimulation(spaceId?: string): void {
  navigate({ page: "new-simulation", spaceId: spaceId ?? selectedSpace()?.id ?? null });
}

export function setTab(tab: SimulationTab): void {
  const now = current();
  if (now.page === "simulation") navigate({ ...now, tab });
}

/** The simulation on screen, or `null`. */
export const selectedSimulation = computed<SimulationSummary | null>(() => {
  const now = current();
  if (now.page !== "simulation") return null;
  return simulations().find((s) => s.id === now.simulationId) ?? null;
});

/** The space on screen, or the one the simulation on screen is in, or `null`. */
export const selectedSpace = computed<Space | null>(() => {
  const now = current();
  const id =
    now.page === "space" || now.page === "new-simulation" ? now.spaceId : (selectedSimulation()?.spaceId ?? null);
  return spaces().find((s) => s.id === id) ?? null;
});
