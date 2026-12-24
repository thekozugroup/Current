import { batch, computed, signal } from "nsh";
import { dismissFootMessage, type FootMessage, footMessage, showFootMessage } from "../../../state/foot-message";
import { dashboardLayout, preferencesReady } from "../../../state/preferences";
import {
  type Arranged, arrangedAfter, defaultFor, defaultLayout, inOrderOf, nameOfLayout, readLayout, sameUnfilled, type Unfilled, type Widget, writeLayout,
} from "./layout";

/** How many changes can be taken back. */
const HISTORY = 100;

/** An arrangement of one's own, or `"default"`, which follows the number of columns. */
type Kept = Widget[] | "default";
/** What is kept, and how a dashboard showed it, which can differ while a run goes on. */
interface State {
  kept: Kept;
  page: Source | null;
  seen: Arranged | null;
}
/** A state to go back to, and what is said of the change that lies between. */
interface Step extends State {
  words: string;
  /** The widget that was changed, or `null` for all of them. */
  id: string | null;
}
/** `null` until the kept layout has been read. */
const current = computed<Kept | null>(() => (preferencesReady() ? (readLayout(dashboardLayout.get()) ?? "default") : null));
const past = signal<Step[]>([]);
const future = signal<Step[]>([]);
/** What the arrangement on screen follows: how many columns the grid has, and which widgets this simulation does not fill. */
const columns = signal(5);
interface Source {
  of: (widgets: readonly Widget[]) => Unfilled;
  focus: (id: string | null) => void;
}
const unfilled = signal<Source | null>(null);
/** The arrangement that is on screen. What comes later goes after it. */
const onScreen = signal<Arranged | null>(null);
export const setColumns = (count: number): void => columns.set(count);
/** What was said last of a change to the widgets. */
let told: FootMessage | null = null;
/**
 * Takes which of its widgets the dashboard on screen does not fill from `of`, until the function it returns is called.
 * `focus` puts the keyboard focus on a widget, or on a sensible neighbour when that is not there.
 */
export function followDashboard(of: Source["of"], focus: Source["focus"]): () => void {
  const source = { of, focus };
  batch(() => {
    unfilled.set(source);
    onScreen.set(null);
  });
  return () => {
    if (unfilled() !== source) return;
    unfilled.set(null);
    // What it says was done, and offers to undo, is not to be seen on another tab.
    if (told !== null && footMessage() === told) dismissFootMessage();
  };
}
/** Whether there is a dashboard on screen, and so something to arrange. */
export const hasDashboard = (): boolean => unfilled() !== null;
/** The arrangement somebody made, or `null` for the default. */
const ownLayout = (): Widget[] | null => {
  const now = current();
  return now === "default" ? null : now;
};
/** What the dashboard on screen does not fill. It stays the same while the same widgets are in it. */
const lacks = computed<Unfilled | null>(() => unfilled()?.of(ownLayout() ?? defaultLayout) ?? null, { equals: sameUnfilled });
/** The arrangement for the dashboard on screen, or `null` without one. */
export const arranged = computed<Arranged | null>(() => {
  const now = lacks();
  return now && arrangedAfter(onScreen(), ownLayout(), columns(), now);
});
/** Takes the arrangement as it is now for what is on screen. The dashboard calls it when another one was drawn. */
export const keepArranged = (): void => onScreen.set(arranged());
const editMode = signal(false);
const lastWords = signal("");
/** What was changed last in edit mode, for those who do not see it. */
export const announcement = (): string => lastWords();

/** The widgets of the Overview, in order: those of every simulation, or while a run goes on, as this page has shown them. */
export function layout(): Widget[] | null {
  if (current() === null) return null;
  return arranged()?.layout ?? ownLayout() ?? defaultFor(columns());
}
export const editing = (): boolean => editMode();
export const canUndo = (): boolean => past().length > 0;
export const canRedo = (): boolean => future().length > 0;

/** How it is now, or `null` before the kept layout has been read. */
function stateNow(): State | null {
  const kept = current();
  return kept && { kept, page: unfilled(), seen: arranged() };
}
/** Keeps an arrangement and shows it as its dashboard did. Another dashboard shows it as it is kept. */
function show({ kept, page, seen }: State): void {
  dashboardLayout.set(kept === "default" ? null : writeLayout(kept));
  onScreen.set(page === unfilled() ? seen : null);
}

/** Puts the focus on a widget, and says whether there is a dashboard on screen to have it. */
function focusOn(id: string | null): boolean {
  const source = unfilled();
  source?.focus(id);
  return source !== null;
}

function change(next: State, id: string | null, words: string): void {
  const before = stateNow();
  if (!before) return;
  batch(() => {
    past.set([...past(), { ...before, words, id }].slice(-HISTORY));
    future.set([]);
    show(next);
    // The bar of edit mode has Undo. Without it, the change brings its own.
    if (editing()) lastWords.set(words);
    else {
      told = { message: words, action: { label: "Undo", onPress: undo }, focusAfter: () => focusOn(id) };
      showFootMessage(told);
    }
  });
}

/**
 * Changes the widget `id` in the layout and keeps it for every simulation and the next launch. What came late in a run
 * is further back on screen than in the kept order, so each of the two is changed in its own. `words` says what the change
 * was, for the foot message that takes it back and for those who do not see it.
 */
export function changeLayout(id: string, to: (layout: Widget[]) => Widget[], words: (next: Widget[]) => string): void {
  const before = layout();
  if (!before) return;
  const next = to(before);
  if (nameOfLayout(next, columns()) === nameOfLayout(before, columns())) return;
  const kept = to(inOrderOf(ownLayout() ?? defaultLayout, before));
  const page = unfilled();
  const seen = page && { from: nameOfLayout(kept, columns()), gone: page.of(kept).gone, layout: next };
  change({ kept, page, seen }, id, words(next));
}

/** Goes back to the default, which is the only arrangement that follows the number of columns. */
export function resetLayout(): void {
  if (current() !== "default") change({ kept: "default", page: null, seen: null }, null, "Default widgets");
}

export function undo(): void {
  const [last, now] = [past().at(-1), stateNow()];
  if (!last || !now) return;
  batch(() => {
    past.set(past().slice(0, -1));
    future.set([...future(), { ...last, ...now }]);
    show(last);
    lastWords.set(`Undone: ${last.words}`);
  });
}

export function redo(): void {
  const [next, now] = [future().at(-1), stateNow()];
  if (!next || !now) return;
  batch(() => {
    future.set(future().slice(0, -1));
    past.set([...past(), { ...next, ...now }]);
    show(next);
    lastWords.set(`Redone: ${next.words}`);
  });
}

/** What Undo and Redo do by key outside edit mode: the focus goes to the widget, and the message of its change goes. */
export function stepByKey(step: "undo" | "redo"): void {
  const id = (step === "undo" ? past() : future()).at(-1)?.id ?? null;
  dismissFootMessage();
  if (step === "undo") undo();
  else redo();
  focusOn(id);
}

/** Undo reaches back to the end of the last round of editing, so a change made from a widget's menu can still be taken back. */
export function setEditing(on: boolean): void {
  batch(() => {
    if (on) {
      // The foot message of the last change offers what the bar now has.
      if (past().length > 0) dismissFootMessage();
    } else {
      past.set([]);
      future.set([]);
    }
    editMode.set(on);
    lastWords.set(on ? "Editing widgets" : "");
  });
}
