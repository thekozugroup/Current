import { batch, computed, signal } from "nsh";
import { dismissFootMessage, showFootMessage } from "../../../state/foot-message";
import { dashboardLayout, preferencesReady } from "../../../state/preferences";
import { type Arranged, defaultAfter, defaultFor, readLayout, type Unfilled, type Widget, writeLayout } from "./layout";

/** How many changes can be taken back. */
const HISTORY = 100;

/** An arrangement of one's own, or `"default"`, which follows the number of columns. */
type Kept = Widget[] | "default";
/** An arrangement to go back to, and what is said of the change that lies between. */
interface Step {
  kept: Kept;
  words: string;
  /** The widget that was changed, or `null` for all of them. */
  id: string | null;
}
/** `null` until the kept layout has been read. */
const current = computed<Kept | null>(() => (preferencesReady() ? (readLayout(dashboardLayout.get()) ?? "default") : null));
const past = signal<Step[]>([]);
const future = signal<Step[]>([]);
/** What the default follows: how many columns the grid on screen has, and which widgets this simulation does not fill. */
const columns = signal(5);
const unfilled = signal<{ of: () => Unfilled; focus: (id: string | null) => void; arranged: Arranged | null } | null>(null);
export const setColumns = (count: number): void => columns.set(count);
/**
 * Takes what the dashboard on screen does not fill from `of`, until the function it returns is called. `focus` puts the
 * keyboard focus on a widget, or on a sensible neighbour when that is not there.
 */
export function followDashboard(of: () => Unfilled, focus: (id: string | null) => void): () => void {
  const source = { of, focus, arranged: null };
  unfilled.set(source);
  return () => {
    if (unfilled() === source) unfilled.set(null);
  };
}
/** Whether there is a dashboard on screen, and so something to arrange. */
export const hasDashboard = (): boolean => unfilled() !== null;
/** In a text, so that the same kinds do not lead to another arrangement. */
const unfilledText = computed(() => JSON.stringify(unfilled()?.of() ?? null));
const fitted = computed(() => {
  const page = unfilled();
  const lacks = JSON.parse(unfilledText()) as Unfilled | null;
  if (page === null || lacks === null) return defaultFor(columns());
  page.arranged = defaultAfter(page.arranged, columns(), lacks);
  return page.arranged.layout;
});
const editMode = signal(false);
const lastWords = signal("");
/** What was changed last in edit mode, for those who do not see it. */
export const announcement = (): string => lastWords();

/** The widgets of every simulation's Overview, in order. */
export function layout(): Widget[] | null {
  const now = current();
  return now === "default" ? fitted() : now;
}
export const editing = (): boolean => editMode();
export const canUndo = (): boolean => past().length > 0;
export const canRedo = (): boolean => future().length > 0;

const show = (next: Kept): void => dashboardLayout.set(next === "default" ? null : writeLayout(next));

function change(next: Kept, id: string | null, words: string): void {
  const before = current();
  if (!before) return;
  batch(() => {
    past.set([...past(), { kept: before, words, id }].slice(-HISTORY));
    future.set([]);
    show(next);
    // The bar of edit mode has Undo. Without it, the change brings its own.
    if (editing()) lastWords.set(words);
    else showFootMessage({ message: words, action: { label: "Undo", onPress: undo }, focusAfter: () => unfilled()?.focus(id) });
  });
}

/**
 * Changes the widget `id` in the layout and keeps it for every simulation and the next launch. `words` says what the change was, for the
 * notice that takes it back and for those who do not see it.
 */
export function changeLayout(id: string, to: (layout: Widget[]) => Widget[], words: (next: Widget[]) => string): void {
  const before = layout();
  if (!before) return;
  const next = to(before);
  if (JSON.stringify(next) !== JSON.stringify(before)) change(next, id, words(next));
}

/** Goes back to the default, which is the only arrangement that follows the number of columns. */
export function resetLayout(): void {
  if (current() !== "default") change("default", null, "Default widgets");
}

export function undo(): void {
  const [last, now] = [past().at(-1), current()];
  if (!last || !now) return;
  batch(() => {
    past.set(past().slice(0, -1));
    future.set([...future(), { ...last, kept: now }]);
    show(last.kept);
    lastWords.set(`Undone: ${last.words}`);
  });
}

export function redo(): void {
  const [next, now] = [future().at(-1), current()];
  if (!next || !now) return;
  batch(() => {
    future.set(future().slice(0, -1));
    past.set([...past(), { ...next, kept: now }]);
    show(next.kept);
    lastWords.set(`Redone: ${next.words}`);
  });
}

/** What Undo and Redo do by key outside edit mode: the focus goes to the widget, and the message of its change goes. */
export function stepByKey(step: "undo" | "redo"): void {
  const id = (step === "undo" ? past() : future()).at(-1)?.id ?? null;
  dismissFootMessage();
  if (step === "undo") undo();
  else redo();
  unfilled()?.focus(id);
}

/** Undo reaches back to the end of the last round of editing, so a change made from a widget's menu can still be taken back. */
export function setEditing(on: boolean): void {
  batch(() => {
    if (on) {
      // The notice of the last change offers what the bar now has.
      if (past().length > 0) dismissFootMessage();
    } else {
      past.set([]);
      future.set([]);
    }
    editMode.set(on);
    lastWords.set(on ? "Editing widgets" : "");
  });
}
