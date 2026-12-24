import { computed, signal } from "nsh";
import { enterPage, holdAsked } from "./arrival";
import { loadSample, simulations, spaces } from "./library";
import { expandSpace } from "./preferences";
import type { SimulationSummary, Space } from "../api/types";

export type SimulationTab = "overview" | "simulation";

/** What the content pane shows. */
export type Route =
  | { page: "home" }
  | { page: "space"; spaceId: string }
  | { page: "simulation"; simulationId: string; tab: SimulationTab }
  /**
   * The setup form. `spaceId` is the space chosen at first, `null` to let the person choose. With
   * `simulationId` it is the setup of that simulation, whatever its status.
   */
  | { page: "new-simulation"; spaceId: string | null; simulationId?: string }
  | { page: "settings" };

const current = signal<Route>({ page: "home" });

/** The page shown now. */
export const route = (): Route => current();

/** Looks at where the app is about to go. Returns `false` to stay, and may go on later with `proceed`. */
export type NavigationGuard = (next: Route, proceed: () => void) => boolean;
let guard: NavigationGuard | null = null;

/** Asks `next` before every change of page, until the function it returns is called. One at a time. */
export function guardNavigation(next: NavigationGuard): () => void {
  guard = next;
  return () => {
    if (guard === next) guard = null;
  };
}

/**
 * Shows `next`, unless the page on screen has unsaved work and the person decides to stay. With `enter` the page takes the
 * keyboard focus wherever that is, else only from what is gone with the last page.
 */
export function navigate(next: Route, enter = false): void {
  const askAgain = holdAsked();
  const go = () => {
    askAgain();
    current.set(next);
    if (enter) enterPage();
  };
  if (guard === null || guard(next, go)) go();
}

function expandSpaceOf(simulationId: string): void {
  const spaceId = simulations().find((s) => s.id === simulationId)?.spaceId;
  if (spaceId) expandSpace(spaceId);
}

/** Shows a simulation, on the tab the last one was on, with its space open in the sidebar. `enter` as for `navigate`. */
export function openSimulation(simulationId: string, enter = false): void {
  const now = current();
  expandSpaceOf(simulationId);
  navigate({ page: "simulation", simulationId, tab: now.page === "simulation" ? now.tab : "overview" }, enter);
}

/** Loads the sample space and shows its simulation. */
export async function openSample(): Promise<void> {
  const sample = await loadSample();
  if (sample) openSimulation(sample.simulationId);
}

export function openSpace(spaceId: string, enter = false): void {
  navigate({ page: "space", spaceId }, enter);
}

/** Shows the page for a new simulation, in `spaceId` or in the space on screen. */
export function openNewSimulation(spaceId?: string): void {
  navigate({ page: "new-simulation", spaceId: spaceId ?? selectedSpace()?.id ?? null });
}

/** Shows the setup of a simulation: to change it, or to read it when its run is complete. */
export function openSetup(simulationId: string): void {
  const spaceId = simulations().find((s) => s.id === simulationId)?.spaceId ?? null;
  expandSpaceOf(simulationId);
  navigate({ page: "new-simulation", spaceId, simulationId });
}

export type SettingsSection = "endpoints" | "general" | "mcp" | "about";
const section = signal<SettingsSection>("endpoints");
/** The part of the settings on screen, which stays until the app quits. */
export const settingsSection = (): SettingsSection => section();
export const setSettingsSection = (next: SettingsSection): void => section.set(next);

/** The page the settings were opened from. */
let beforeSettings: Route = { page: "home" };

/** Shows the settings, at `at` or where they were last. */
export function openSettings(at?: SettingsSection): void {
  if (at) section.set(at);
  if (current().page !== "settings") beforeSettings = current();
  navigate({ page: "settings" });
}

/** Lets the way back from the settings lead to a simulation, as what was entered before them was saved as that one. */
export function returnFromSettingsTo(simulationId: string): void {
  beforeSettings = { page: "simulation", simulationId, tab: "overview" };
}

/** Goes back from the settings to the page they were opened from, or home when that is gone. */
export function closeSettings(): void {
  const back = beforeSettings;
  const gone =
    back.page === "simulation" || back.page === "new-simulation"
      ? back.simulationId !== undefined && !simulations().some((one) => one.id === back.simulationId)
      : back.page === "space" && !spaces().some((one) => one.id === back.spaceId);
  navigate(gone ? { page: "home" } : back);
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

/** The simulation on screen, on its own page or in the setup form, or `null`. */
export const currentSimulation = computed<SimulationSummary | null>(() => {
  const now = current();
  const id = now.page === "simulation" || now.page === "new-simulation" ? now.simulationId : undefined;
  return simulations().find((s) => s.id === id) ?? null;
});

/** The space on screen, or the one the simulation on screen is in, or `null`. */
export const selectedSpace = computed<Space | null>(() => {
  const now = current();
  const id =
    now.page === "space" || now.page === "new-simulation" ? now.spaceId : (selectedSimulation()?.spaceId ?? null);
  return spaces().find((s) => s.id === id) ?? null;
});
