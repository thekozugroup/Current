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

/** The core's limits, which the form shows before it is asked. */
export const LIMITS = {
  factors: 20,
  segments: 12,
  outcomes: 8,
  events: 20,
  options: 10,
  people: { min: 4, max: 200 },
  rounds: { min: 0, max: 20 },
} as const;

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

/** An empty form. It starts with one factor to fill in, as that is what a scenario is made of. */
export const blankForm = (): FormValues => ({
  question: "",
  context: "",
  factors: [newFactor()],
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
    factors: config.factors.length > 0 ? config.factors.map((factor) => ({ ...factor })) : [newFactor()],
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
 * The setup to send. Rows that hold nothing are left out: the factor row the form starts with, options not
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

const isSplitEvenly = (segments: SegmentRow[]): boolean =>
  segments.length === 0 || splitEvenly(segments).every(({ share }, index) => share === segments[index]!.share);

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

type Row = FactorRow | SegmentRow | OutcomeRow | EventRow;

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

export const errorKey = (list: "factors" | "segments" | "outcomes" | "events", id: string, input: string): string =>
  `${list}.${id}.${input}`;

const ROW = /^(factors|population\.segments|outcomes|events)\[(\d+)\](?:\.(\w+))?/;

/** Which input a field of `config` is, by the names of `errorKey` or the plain name of a single input. */
export function inputOf(field: string, config: SimulationConfig): string {
  const path = field.replace(/^config\./, "");
  if (path === "population.segments") return "shares";
  const row = ROW.exec(path);
  if (!row) return path.replace(/^population\./, "");
  const list = row[1] === "population.segments" ? "segments" : (row[1] as "factors" | "outcomes" | "events");
  const rows: { id: string }[] = list === "segments" ? config.population.segments : config[list];
  return errorKey(list, rows[Number(row[2])]?.id ?? "", row[3] ?? "name");
}

export function errorsFrom(fields: FieldError[], config: SimulationConfig): FormErrors {
  const errors: FormErrors = {};
  // The first message for an input wins: the core lists the basic problem first.
  for (const { field, message } of fields) errors[inputOf(field, config)] ??= message;
  return errors;
}

/**
 * What a run still needs. The core checks the same and more when a run starts. Asking here first keeps a
 * press on Run from leaving an unfinished draft in the sidebar.
 */
export function missingFor(config: SimulationConfig, endpointModel: string): FieldError[] {
  const missing: FieldError[] = [];
  const need = (ok: boolean, field: string, message: string) => {
    if (!ok) missing.push({ field: `config.${field}`, message });
  };
  need(!!config.question.trim(), "question", "Write the question you want answered.");
  config.factors.forEach((factor, i) => {
    need(!!factor.name.trim(), `factors[${i}].name`, "Name this factor or remove it.");
    need(!!factor.value.trim(), `factors[${i}].value`, "Enter a value for this factor or remove it.");
  });
  const { segments } = config.population;
  segments.forEach((segment, i) =>
    need(!!segment.name.trim(), `population.segments[${i}].name`, "Name this segment or remove it."),
  );
  const total = segments.reduce((sum, { share }) => sum + share, 0);
  need(
    segments.length === 0 || Math.abs(total - 100) < 0.5,
    "population.shares",
    "Make the shares add up to 100%, or split them evenly.",
  );
  config.outcomes.forEach((outcome, i) => {
    need(!!outcome.prompt.trim(), `outcomes[${i}].prompt`, "Write the question for this outcome or remove it.");
    if (outcome.kind === "choice") {
      need(outcome.options.length >= 2, `outcomes[${i}].options`, "Add between 2 and 10 options.");
    }
    if (outcome.kind === "scale") {
      need(
        (outcome.scaleMin ?? 0) < (outcome.scaleMax ?? 0),
        `outcomes[${i}].scaleMax`,
        "Set the highest value above the lowest.",
      );
    }
  });
  config.events.forEach((event, i) => {
    need(!!event.content.trim(), `events[${i}].content`, "Write what happens or remove this event.");
    need(event.round <= config.rounds, `events[${i}].round`, `Choose a round between 1 and ${config.rounds}.`);
  });
  need(config.providerId !== null, "providerId", "Choose an endpoint to run on.");
  need(config.providerId === null || !!(config.model.trim() || endpointModel), "model", "Choose a model.");
  return missing;
}
