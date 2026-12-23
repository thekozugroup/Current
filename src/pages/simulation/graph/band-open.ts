import { signal, Storage } from "nsh";

const KEY = "simulation.inputs.open";

/** What the person chose, or `null` while the window's height decides. */
const chosen = signal<boolean | null>(null);
void Storage.getItem(KEY).then((stored) => {
  if (stored === "true" || stored === "false") chosen.set(stored === "true");
});

/** Whether the inputs and outputs are shown whole. */
export const bandOpen = (): boolean | null => chosen();

/** Keeps the choice for every simulation and the next launch. */
export function setBandOpen(open: boolean): void {
  chosen.set(open);
  Storage.setItem(KEY, String(open)).catch((reason: unknown) => console.warn(`${KEY}:`, String(reason)));
}
