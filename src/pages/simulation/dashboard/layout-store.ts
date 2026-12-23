import { batch, computed, signal, Storage } from "nsh";
import { defaultFor, readLayout, type Widget, type WidgetKind, writeLayout } from "./layout";

const KEY = "dashboard.layout";
/** How many changes can be taken back. */
const HISTORY = 100;

/** An arrangement of one's own, or `"default"`, which follows the number of columns. */
type Kept = Widget[] | "default";
/** `null` until the kept layout has been read. */
const current = signal<Kept | null>(null);
const past = signal<Kept[]>([]);
const future = signal<Kept[]>([]);
/** What the default follows: how many columns the grid on screen has, and which widgets have nothing to show in it. */
const columns = signal(5);
const spare = signal<{ of: () => readonly WidgetKind[] } | null>(null);
export const setColumns = (count: number): void => columns.set(count);
/** Takes the kinds that have nothing to show from `of`, until the function it returns is called. */
export function followSpare(of: () => readonly WidgetKind[]): () => void {
  const source = { of };
  spare.set(source);
  return () => {
    if (spare() === source) spare.set(null);
  };
}
/** In one text, so that the same kinds do not lead to another arrangement. */
const spareKinds = computed(() => (spare()?.of() ?? []).join());
const fitted = computed(() => defaultFor(columns(), spareKinds() === "" ? [] : (spareKinds().split(",") as WidgetKind[])));
const editMode = signal(false);

void Storage.getItem(KEY)
  .catch(() => null)
  .then((text) => current.set(readLayout(text) ?? "default"));

/** The widgets of every simulation's Overview, in order. */
export function layout(): Widget[] | null {
  const now = current();
  return now === "default" ? fitted() : now;
}
export const editing = (): boolean => editMode();
export const canUndo = (): boolean => past().length > 0;
export const canRedo = (): boolean => future().length > 0;

function show(next: Kept): void {
  current.set(next);
  const kept = next === "default" ? Storage.removeItem(KEY) : Storage.setItem(KEY, writeLayout(next));
  kept.catch((reason: unknown) => console.warn(`${KEY}:`, String(reason)));
}

function change(next: Kept): void {
  const before = current();
  if (!before) return;
  batch(() => {
    past.set([...past(), before].slice(-HISTORY));
    future.set([]);
    show(next);
  });
}

/** Changes the layout and keeps it for every simulation and the next launch. */
export function changeLayout(to: (layout: Widget[]) => Widget[]): void {
  const before = layout();
  if (!before) return;
  const next = to(before);
  if (writeLayout(next) !== writeLayout(before)) change(next);
}

/** Goes back to the default, which is the only arrangement that follows the number of columns. */
export function resetLayout(): void {
  if (current() !== "default") change("default");
}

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
