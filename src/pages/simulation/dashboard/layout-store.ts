import { batch, signal, Storage } from "nsh";
import { defaultLayout, readLayout, type Widget, writeLayout } from "./layout";

const KEY = "dashboard.layout";
/** How many changes can be taken back. */
const HISTORY = 100;

/** `null` until the kept layout has been read. */
const current = signal<Widget[] | null>(null);
const past = signal<Widget[][]>([]);
const future = signal<Widget[][]>([]);
const editMode = signal(false);

void Storage.getItem(KEY)
  .catch(() => null)
  .then((text) => current.set(readLayout(text)));

/** The widgets of every simulation's Overview, in order. */
export const layout = (): Widget[] | null => current();
export const editing = (): boolean => editMode();
export const canUndo = (): boolean => past().length > 0;
export const canRedo = (): boolean => future().length > 0;

function show(next: Widget[]): void {
  current.set(next);
  Storage.setItem(KEY, writeLayout(next)).catch((reason: unknown) => console.warn(`${KEY}:`, String(reason)));
}

/** Changes the layout and keeps it for every simulation and the next launch. */
export function changeLayout(change: (layout: Widget[]) => Widget[]): void {
  const before = current();
  if (!before) return;
  const next = change(before);
  if (writeLayout(next) === writeLayout(before)) return;
  batch(() => {
    past.set([...past(), before].slice(-HISTORY));
    future.set([]);
    show(next);
  });
}

export const resetLayout = (): void => changeLayout(() => [...defaultLayout]);

export function undo(): void {
  const [before, now] = [past().at(-1), current()];
  if (!before || !now) return;
  batch(() => {
    past.set(past().slice(0, -1));
    future.set([...future(), now]);
    show(before);
  });
}

export function redo(): void {
  const [after, now] = [future().at(-1), current()];
  if (!after || !now) return;
  batch(() => {
    future.set(future().slice(0, -1));
    past.set([...past(), now]);
    show(after);
  });
}

/** Undo reaches back to where this round of editing began. */
export function setEditing(on: boolean): void {
  batch(() => {
    editMode.set(on);
    past.set([]);
    future.set([]);
  });
}
