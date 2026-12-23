import { batch, computed, signal, Storage } from "nsh";
import { dismissNotice, showNotice } from "../../../state/notices";
import { defaultFor, readLayout, type Unfilled, type Widget, writeLayout } from "./layout";

const KEY = "dashboard.layout";
/** How many changes can be taken back. */
const HISTORY = 100;

/** An arrangement of one's own, or `"default"`, which follows the number of columns. */
type Kept = Widget[] | "default";
/** An arrangement to go back to, and what is said of the change that lies between. */
interface Step {
  kept: Kept;
  words: string;
}
/** `null` until the kept layout has been read. */
const current = signal<Kept | null>(null);
const past = signal<Step[]>([]);
const future = signal<Step[]>([]);
/** What the default follows: how many columns the grid on screen has, and which widgets this simulation does not fill. */
const columns = signal(5);
const unfilled = signal<{ of: () => Unfilled } | null>(null);
export const setColumns = (count: number): void => columns.set(count);
/** Takes what the dashboard on screen does not fill from `of`, until the function it returns is called. */
export function followDashboard(of: () => Unfilled): () => void {
  const source = { of };
  unfilled.set(source);
  return () => {
    if (unfilled() === source) unfilled.set(null);
  };
}
/** Whether there is a dashboard on screen, and so something to arrange. */
export const hasDashboard = (): boolean => unfilled() !== null;
/** In a text, so that the same kinds do not lead to another arrangement. */
const unfilledText = computed(() => JSON.stringify(unfilled()?.of() ?? null));
const fitted = computed(() => defaultFor(columns(), (JSON.parse(unfilledText()) as Unfilled | null) ?? undefined));
const editMode = signal(false);
const lastWords = signal("");
/** What was changed last in edit mode, for those who do not see it. */
export const announcement = (): string => lastWords();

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

function change(next: Kept, words: string): void {
  const before = current();
  if (!before) return;
  batch(() => {
    past.set([...past(), { kept: before, words }].slice(-HISTORY));
    future.set([]);
    show(next);
    // The bar of edit mode has Undo. Without it, the change brings its own.
    if (editing()) lastWords.set(words);
    else showNotice({ message: words, action: { label: "Undo", onPress: undo } });
  });
}

/**
 * Changes the layout and keeps it for every simulation and the next launch. `words` says what the change was, for the
 * notice that takes it back and for those who do not see it.
 */
export function changeLayout(to: (layout: Widget[]) => Widget[], words: (next: Widget[]) => string): void {
  const before = layout();
  if (!before) return;
  const next = to(before);
  if (writeLayout(next) !== writeLayout(before)) change(next, words(next));
}

/** Goes back to the default, which is the only arrangement that follows the number of columns. */
export function resetLayout(): void {
  if (current() !== "default") change("default", "Default widgets");
}

export function undo(): void {
  const [last, now] = [past().at(-1), current()];
  if (!last || !now) return;
  batch(() => {
    past.set(past().slice(0, -1));
    future.set([...future(), { kept: now, words: last.words }]);
    show(last.kept);
    lastWords.set(`Undone: ${last.words}`);
  });
}

export function redo(): void {
  const [next, now] = [future().at(-1), current()];
  if (!next || !now) return;
  batch(() => {
    future.set(future().slice(0, -1));
    past.set([...past(), { kept: now, words: next.words }]);
    show(next.kept);
    lastWords.set(`Redone: ${next.words}`);
  });
}

/** Undo reaches back to the end of the last round of editing, so a change made from a widget's menu can still be taken back. */
export function setEditing(on: boolean): void {
  batch(() => {
    if (on) {
      // The notice of the last change offers what the bar now has.
      if (past().length > 0) dismissNotice();
    } else {
      past.set([]);
      future.set([]);
    }
    editMode.set(on);
    lastWords.set(on ? "Editing widgets" : "");
  });
}
