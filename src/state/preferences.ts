import { setColorScheme, setFontScale, signal, Storage } from "nsh";
import { tellsTextSize } from "../api/native";

/** A value the app keeps between launches. */
interface Preference<T> {
  get: () => T;
  set: (value: T) => void;
}

const loads: Promise<void>[] = [];

/** A preference kept as JSON under `key`. `accept` turns away what an older or damaged entry holds. */
function preference<T>(key: string, initial: T, accept: (stored: unknown) => stored is T): Preference<T> {
  const value = signal<T>(initial);
  loads.push(
    Storage.getItem(key).then((text) => {
      if (text === null) return;
      try {
        const stored: unknown = JSON.parse(text);
        if (accept(stored)) value.set(stored);
      } catch {
        // Not JSON: the preference starts over.
      }
    }),
  );
  return {
    get: () => value(),
    set: (next) => {
      value.set(next);
      // A full storage only costs the next launch this choice.
      Storage.setItem(key, JSON.stringify(next)).catch((reason: unknown) => console.warn(`${key}:`, String(reason)));
    },
  };
}

export type Appearance = "system" | "light" | "dark";

export const SIDEBAR_MIN_WIDTH = 200;
export const SIDEBAR_MAX_WIDTH = 360;

export const appearance = preference<Appearance>(
  "appearance",
  "system",
  (stored): stored is Appearance => stored === "system" || stored === "light" || stored === "dark",
);
/** Keeps `next` and shows it. */
export function setAppearance(next: Appearance): void {
  appearance.set(next);
  setColorScheme(next);
}

export type TextSize = "default" | "large" | "larger";
const textScales: Record<TextSize, number | "system"> = { default: "system", large: 1.15, larger: 1.3 };

/** The text size of the app's own, for a system that does not tell the one chosen in its settings. */
export const textSize = preference<TextSize>(
  "text.size",
  "default",
  (stored): stored is TextSize => stored === "default" || stored === "large" || stored === "larger",
);
/** Keeps `next` and shows all text at that size. */
export function setTextSize(next: TextSize): void {
  textSize.set(next);
  setFontScale(textScales[next]);
}
export const sidebarWidth = preference(
  "sidebar.width",
  240,
  (stored): stored is number =>
    typeof stored === "number" && stored >= SIDEBAR_MIN_WIDTH && stored <= SIDEBAR_MAX_WIDTH,
);
export const sidebarVisible = preference(
  "sidebar.visible",
  true,
  (stored): stored is boolean => typeof stored === "boolean",
);
/** An arrangement of widgets as it is kept. What each entry says is read by `dashboard/layout.ts`, as another version may have written it. */
export interface StoredLayout {
  version: number;
  widgets: readonly unknown[];
}
export function isStoredLayout(stored: unknown): stored is StoredLayout {
  if (typeof stored !== "object" || stored === null) return false;
  const { version, widgets } = stored as Partial<Record<keyof StoredLayout, unknown>>;
  return typeof version === "number" && Array.isArray(widgets);
}
/** The person's own arrangement of an Overview's widgets, as `dashboard/layout.ts` writes and reads it, or `null` for the default. */
export const dashboardLayout = preference<StoredLayout | null>(
  "dashboard.layout",
  null,
  (stored): stored is StoredLayout | null => stored === null || isStoredLayout(stored),
);
/** Whether the inputs and outputs over a graph are shown whole, for every simulation, or `null` while the window's height decides. */
export const inputsOpen = preference<boolean | null>(
  "simulation.inputs.open",
  null,
  (stored): stored is boolean | null => stored === null || typeof stored === "boolean",
);
function isIds(stored: unknown): stored is string[] {
  return Array.isArray(stored) && stored.every((id) => typeof id === "string");
}
/** The ids of the spaces open in the sidebar's tree. */
export const openSpaces = preference<string[]>(
  "spaces.open",
  [],
  isIds,
);
/** Opens a space in the sidebar, so that what is in it shows. */
export function expandSpace(id: string): void {
  if (!openSpaces.get().includes(id)) openSpaces.set([...openSpaces.get(), id]);
}

/** The ids of the simulations whose run ended while their page was not open. */
export const unseenRuns = preference<string[]>("runs.unseen", [], isIds);

const isIdOrNull = (stored: unknown): stored is string | null => stored === null || typeof stored === "string";
/** The simulation that was open last, which the next launch opens. */
export const lastSimulation = preference<string | null>("simulation.last", null, isIdOrNull);
/** The endpoint the last setup used, which the next one starts with. */
export const lastEndpoint = preference<string | null>("endpoint.last", null, isIdOrNull);
/** The model the last setup used on each endpoint, by its id, for endpoints without a default model. */
export const lastModels = preference<Record<string, string>>(
  "endpoint.models",
  {},
  (stored): stored is Record<string, string> =>
    typeof stored === "object" && stored !== null && Object.values(stored).every((model) => typeof model === "string"),
);

const ready = signal(false);

/** Whether the kept values have been read. It takes one turn, as they are in memory by then. */
export const preferencesReady = (): boolean => ready();
void Promise.allSettled(loads).then(() => {
  setColorScheme(appearance.get());
  if (!tellsTextSize()) setFontScale(textScales[textSize.get()]);
  ready.set(true);
});
