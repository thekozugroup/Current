/** What the setup form holds, and how it becomes a request and back. Nothing here draws or asks the core. */
import type { FieldError, OutcomeKind, SimulationConfig } from "../../api/types";

export interface FactorRow {
  id: string;
  name: string;
  value: string;
  /** `null` while the row shows no note. */
  note: string | null;
}
export interface SegmentRow {
  id: string;
  name: string;
  description: string;
  share: number | null;
}
export interface OptionRow {
  id: string;
  text: string;
}
export interface OutcomeRow {
  id: string;
  kind: OutcomeKind;
  prompt: string;
  options: OptionRow[];
  scaleMin: number | null;
  scaleMax: number | null;
  minLabel: string;
  maxLabel: string;
}
export interface EventRow {
  id: string;
  round: number;
  content: string;
}

export interface FormValues {
  question: string;
  context: string;
  factors: FactorRow[];
  size: number | null;
  segments: SegmentRow[];
  outcomes: OutcomeRow[];
  events: EventRow[];
  rounds: number | null;
  providerId: string | null;
  model: string;
  proposition: string;
  temperature: number | null;
  /** In percent. The core takes a share of 1. */
  activeShare: number | null;
  stabilityCheck: boolean;
  concurrency: number | null;
  seed: number | null;
}

const DEFAULTS = { size: 24, rounds: 6, temperature: 0.8, activeShare: 60, concurrency: 4 } as const;

const newId = (): string => `row-${Math.random().toString(36).slice(2, 12)}`;

export const newFactor = (): FactorRow => ({ id: newId(), name: "", value: "", note: null });
export const newSegment = (): SegmentRow => ({ id: newId(), name: "", description: "", share: null });
export const newOption = (text = ""): OptionRow => ({ id: newId(), text });
export const newEvent = (round: number): EventRow => ({ id: newId(), round, content: "" });
export const newOutcome = (): OutcomeRow => ({
  id: newId(),
  kind: "choice",
  prompt: "",
  options: [newOption(), newOption()],
  scaleMin: 0,
  scaleMax: 10,
  minLabel: "",
  maxLabel: "",
});

/** An empty form. */
export const blankForm = (): FormValues => ({
  question: "",
  context: "",
  factors: [],
  size: DEFAULTS.size,
  segments: [],
  outcomes: [],
  events: [],
  rounds: DEFAULTS.rounds,
  providerId: null,
  model: "",
  proposition: "",
  temperature: DEFAULTS.temperature,
  activeShare: DEFAULTS.activeShare,
  stabilityCheck: true,
  concurrency: DEFAULTS.concurrency,
  seed: null,
});

export function formFrom(config: SimulationConfig): FormValues {
  return {
    question: config.question,
    context: config.context,
    factors: config.factors.map((factor) => ({ ...factor })),
    size: config.population.size,
    segments: config.population.segments.map((segment) => ({ ...segment })),
    outcomes: config.outcomes.map((outcome) => {
      const options = outcome.options.map((text) => newOption(text));
      while (options.length < 2) options.push(newOption());
      return {
        id: outcome.id,
        kind: outcome.kind,
        prompt: outcome.prompt,
        options,
        scaleMin: outcome.scaleMin ?? 0,
        scaleMax: outcome.scaleMax ?? 10,
        minLabel: outcome.minLabel ?? "",
        maxLabel: outcome.maxLabel ?? "",
      };
    }),
    events: config.events.map((event) => ({ ...event })),
    rounds: config.rounds,
    providerId: config.providerId,
    model: config.model,
    proposition: config.proposition,
    temperature: config.temperature,
    activeShare: Math.round(config.activeShare * 100),
    stabilityCheck: config.stabilityCheck,
    concurrency: config.concurrency,
    seed: config.seed,
  };
}

const isBlankFactor = (factor: FactorRow): boolean =>
  !factor.name.trim() && !factor.value.trim() && !factor.note?.trim();

/**
 * The setup to send. Rows that hold nothing are left out: factors and options not
 * written yet, and events while there are no rounds for them.
 */
export function configFrom(form: FormValues): SimulationConfig {
  const rounds = form.rounds ?? DEFAULTS.rounds;
  return {
    question: form.question,
    proposition: form.proposition,
    context: form.context,
    factors: form.factors
      .filter((factor) => !isBlankFactor(factor))
      .map(({ id, name, value, note }) => ({ id, name, value, note: note?.trim() ? note : null })),
    population: {
      size: form.size ?? DEFAULTS.size,
      segments: form.segments.map((segment) => ({ ...segment, share: segment.share ?? 0 })),
    },
    outcomes: form.outcomes.map((outcome) => {
      const scale = outcome.kind === "scale";
      return {
        id: outcome.id,
        kind: outcome.kind,
        prompt: outcome.prompt,
        options: outcome.kind === "choice" ? outcome.options.map(({ text }) => text).filter((text) => text.trim()) : [],
        scaleMin: scale ? (outcome.scaleMin ?? 0) : null,
        scaleMax: scale ? (outcome.scaleMax ?? 10) : null,
        minLabel: scale && outcome.minLabel.trim() ? outcome.minLabel : null,
        maxLabel: scale && outcome.maxLabel.trim() ? outcome.maxLabel : null,
      };
    }),
    events: rounds === 0 ? [] : form.events.map((event) => ({ ...event })),
    rounds,
    providerId: form.providerId,
    model: form.model,
    temperature: form.temperature ?? DEFAULTS.temperature,
    concurrency: form.concurrency ?? DEFAULTS.concurrency,
    activeShare: (form.activeShare ?? DEFAULTS.activeShare) / 100,
    stabilityCheck: form.stabilityCheck,
    seed: form.seed,
  };
}

/** Whether the form asks for the same as it did, whatever rows it shows. */
export const sameSetup = (a: SimulationConfig, b: SimulationConfig): boolean => JSON.stringify(a) === JSON.stringify(b);

/** A name for a simulation nobody named: the start of its question, cut between words. */
export function nameFrom(question: string): string {
  const text = question.trim().replace(/\s+/g, " ");
  if (!text) return "Untitled simulation";
  if (text.length <= 60) return text.replace(/\?$/, "");
  const cut = text.slice(0, 60);
  return `${cut.slice(0, Math.max(cut.lastIndexOf(" "), 30)).replace(/[,;:.]$/, "")}…`;
}

/** What the segments' shares add up to, or `null` without segments. */
export const shareTotal = (segments: SegmentRow[]): number | null =>
  segments.length === 0 ? null : Math.round(segments.reduce((sum, { share }) => sum + (share ?? 0), 0) * 10) / 10;

/** Whole percentages that add up to 100, the first ones a point larger where it does not divide. */
export function splitEvenly(segments: SegmentRow[]): SegmentRow[] {
  const base = Math.floor(100 / segments.length);
  const extra = 100 - base * segments.length;
  return segments.map((segment, index) => ({ ...segment, share: base + (index < extra ? 1 : 0) }));
}

/** Whether splitting the shares evenly would change nothing. */
export const isSplitEvenly = (segments: SegmentRow[]): boolean =>
  segments.length === 0 || splitEvenly(segments).every(({ share }, index) => share === segments[index]?.share);

/** Adds a segment. Even shares stay even. Other shares stay, and the new segment gets what is left of 100. */
export function withSegment(segments: SegmentRow[], added: SegmentRow): SegmentRow[] {
  if (isSplitEvenly(segments)) return splitEvenly([...segments, added]);
  return [...segments, { ...added, share: Math.max(0, 100 - (shareTotal(segments) ?? 0)) }];
}

/** Takes a segment out. Even shares stay even, and other shares are left for the person to change. */
export function withoutSegment(segments: SegmentRow[], id: string): SegmentRow[] {
  const rest = segments.filter((segment) => segment.id !== id);
  return isSplitEvenly(segments) && rest.length > 0 ? splitEvenly(rest) : rest;
}

/** The form's lists and what a row of each holds. */
export interface Rows {
  factors: FactorRow;
  segments: SegmentRow;
  outcomes: OutcomeRow;
  events: EventRow;
}
export type RowList = keyof Rows;
type Row = Rows[RowList];

/** How to read a list of the form, write it, and add and take out a row. */
interface List<R> {
  of: (form: FormValues) => R[];
  as: (rows: R[]) => Partial<FormValues>;
  add: (rows: R[], row: R) => R[];
  remove: (rows: R[], id: string) => R[];
}
const append = <R,>(rows: R[], row: R): R[] => [...rows, row];
const without = <R extends { id: string }>(rows: R[], id: string): R[] => rows.filter((row) => row.id !== id);
export const LISTS: { [L in RowList]: List<Rows[L]> } = {
  factors: { of: ({ factors }) => factors, as: (factors) => ({ factors }), add: append, remove: without },
  segments: { of: ({ segments }) => segments, as: (segments) => ({ segments }), add: withSegment, remove: withoutSegment },
  outcomes: { of: ({ outcomes }) => outcomes, as: (outcomes) => ({ outcomes }), add: append, remove: without },
  events: { of: ({ events }) => events, as: (events) => ({ events }), add: append, remove: without },
};

/** Whether a row holds something a person wrote, so that taking it out loses work. */
export function hasText(row: Row): boolean {
  const texts =
    "options" in row
      ? [row.prompt, row.minLabel, row.maxLabel, ...row.options.map(({ text }) => text)]
      : "content" in row
        ? [row.content]
        : "share" in row
          ? [row.name, row.description]
          : [row.name, row.value, row.note ?? ""];
  return texts.some((text) => text.trim() !== "");
}

/** Problems by input. An input in a list goes by its row's id, so a message stays with its row. */
export type FormErrors = Record<string, string>;

export const errorKey = (list: RowList, id: string, input: string): string =>
  `${list}.${id}.${input}`;

/** What the button is called that adds to a list, and the one that brings back what was taken out of it. */
export const addKey = (list: RowList): string => `${list}.add`;
export const undoKey = (list: RowList): string => `${list}.undo`;

const ROW = /^(factors|population\.segments|outcomes|events)\[(\d+)\](?:\.(\w+))?/;
/** The form's lists by what `config` calls them. */
const LIST_AT: Record<string, RowList | undefined> = {
  factors: "factors",
  "population.segments": "segments",
  outcomes: "outcomes",
  events: "events",
};

/** Which input a field of `config` is, by the names of `errorKey` or the plain name of a single input. */
export function inputOf(field: string, config: SimulationConfig): string {
  const path = field.replace(/^config\./, "");
  if (path === "population.segments") return "shares";
  const [, called = "", at, input = "name"] = ROW.exec(path) ?? [];
  const list = LIST_AT[called];
  if (!list) return path.replace(/^population\./, "");
  const rows: { id: string }[] = list === "segments" ? config.population.segments : config[list];
  return errorKey(list, rows[Number(at)]?.id ?? "", input);
}

export function errorsFrom(fields: FieldError[], config: SimulationConfig): FormErrors {
  const errors: FormErrors = {};
  // The first message for an input wins: the core lists the basic problem first.
  for (const { field, message } of fields) errors[inputOf(field, config)] ??= message;
  return errors;
}
