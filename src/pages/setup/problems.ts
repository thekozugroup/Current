import { signal, type ViewRef } from "nsh";
import type { Focusable } from "../../ui";
import { errorKey, type FormErrors, type FormValues, type RowList } from "./form";

/** A row's inputs from first to last. */
export const ROW_INPUTS: Record<RowList, readonly [string, ...string[]]> = {
  factors: ["name", "value", "note"],
  segments: ["name", "share", "description"],
  outcomes: ["prompt", "options", "scaleMin", "minLabel", "scaleMax", "maxLabel"],
  events: ["round", "content"],
};

/** Inputs that Advanced hides while it is closed. */
const ADVANCED = ["activeShare", "temperature", "concurrency", "seed"];

/** Inputs of the form alone, which the core's check of a setup says nothing about. */
const OWN_CHECKS = ["space", "name"];

/** The form's inputs from top to bottom. */
function inOrder(form: FormValues): string[] {
  const rows = (list: RowList) =>
    form[list].flatMap((row) => ROW_INPUTS[list].map((input) => errorKey(list, row.id, input)));
  return [
    "space",
    "name",
    "question",
    "context",
    ...rows("factors"),
    "size",
    ...rows("segments"),
    "shares",
    "proposition",
    ...rows("outcomes"),
    "rounds",
    ...rows("events"),
    "providerId",
    "model",
    ...ADVANCED,
  ];
}

/** What is wrong with the form, input by input, and the way to each input. */
export function createProblems(form: () => FormValues, openAdvanced: () => void) {
  /** What a press on Run or Save found. It stays until the input changes. */
  const found = signal<FormErrors>({});
  /** What the core says about values as they are typed, such as a number out of range. */
  const live = signal<FormErrors>({});
  const all = (): FormErrors => ({ ...live(), ...found() });

  const anchors = new Map<string, ViewRef>();
  const inputs = new Map<string, Focusable>();

  const openAdvancedFor = (problems: FormErrors): void => {
    if (ADVANCED.some((key) => key in problems)) openAdvanced();
  };
  /** Scrolls to an input and gives it the keyboard focus. */
  const showInput = (key: string): void => {
    // Once the messages are laid out, as they push the inputs down.
    setTimeout(() => {
      // A row's inputs share the anchor of their row, `list.id`.
      const anchor = anchors.get(key) ?? anchors.get(key.split(".").slice(0, 2).join("."));
      inputs.get(key)?.focus();
      anchor?.reveal({ vertical: "center" });
    }, 0);
  };
  const showFirst = (): void => {
    const problems = all();
    openAdvancedFor(problems);
    const first = inOrder(form()).find((key) => key in problems) ?? Object.keys(problems)[0];
    if (first !== undefined) showInput(first);
  };

  return {
    /** Gives an input or a button the keyboard focus once it is there, and scrolls no further than that takes. */
    focus: (key: string): void => void setTimeout(() => inputs.get(key)?.focus(), 0),
    /** What is wrong with the input `key`. */
    error: (key: string): string | undefined => all()[key],
    count: (): number => Object.keys(all()).length,
    showInput,
    /** Shows the first input with a problem. */
    showFirst,
    /** Shows what keeps the form from being saved or run, and goes to the first of it. */
    show: (next: FormErrors): void => {
      found.set(next);
      showFirst();
    },
    /** Shows what the core refuses to work with as it is typed. */
    showLive: (next: FormErrors): void => {
      live.set(next);
      openAdvancedFor(next);
    },
    /** Brings the problems on screen up to date after an edit. New ones wait for the next press on Run. */
    refresh: (now: FormErrors): void => {
      const still: FormErrors = {};
      for (const [key, message] of Object.entries(found())) {
        const next = OWN_CHECKS.includes(key) ? message : now[key];
        if (next !== undefined) still[key] = next;
      }
      live.set({});
      found.set(still);
    },
    /** Drops what was found about inputs that are being changed. */
    forget: (keys: string[]): void => {
      if (!keys.some((key) => key in found())) return;
      found.set(Object.fromEntries(Object.entries(found()).filter(([key]) => !keys.includes(key))));
    },
    clear: (): void => found.set({}),
    /** Names the view to scroll to for the input or row `key`. */
    anchor: (key: string) => (view: ViewRef) => void anchors.set(key, view),
    /** Names the input that takes the keyboard focus when `key` has a problem. */
    input: (key: string) => (field: Focusable) => void inputs.set(key, field),
  };
}

export type Problems = ReturnType<typeof createProblems>;
