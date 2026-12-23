import { setColorScheme, signal, Storage } from "nsh";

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
/** The ids of the spaces open in the sidebar's tree. */
export const openSpaces = preference<string[]>(
  "spaces.open",
  [],
  (stored): stored is string[] => Array.isArray(stored) && stored.every((id) => typeof id === "string"),
);

const ready = signal(false);

/** Whether the kept values have been read. It takes one turn, as they are in memory by then. */
export const preferencesReady = (): boolean => ready();
void Promise.allSettled(loads).then(() => {
  setColorScheme(appearance.get());
  ready.set(true);
});
