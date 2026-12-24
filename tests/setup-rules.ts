/**
 * The engine's rules for a setup, for the fake core: how it tidies one, what it refuses, and what a run takes. They
 * follow `api/validate.rs`, `engine/estimate.rs`, `engine/population.rs` and `statement.rs` in
 * `crates/current-core/src`. `.live/rules.test.tsx` holds the fake against the engine.
 */
import { LIMITS } from "../src/api/limits";
import type { ErrorReason, Estimate, FieldError, Provider, SimulationConfig } from "../src/api/types";
import { fill, setup as words, warnings as say } from "./engine-sentences";

/** Most of the background that a run reads, in characters. */
const MOST_CONTEXT = 12_000;
/** Most characters of an endpoint's name. */
export const ENDPOINT_NAME = 80;

export const grouped = (count: number): string => count.toLocaleString("en-US");
const oneLine = (text: string): string => text.trim().split(/\s+/).join(" ");
const optional = (text: string | null | undefined): string | null => text?.trim() || null;

/** A setup without spaces around its texts, and with only the fields that the kind of each outcome has. */
export function tidy(config: SimulationConfig): SimulationConfig {
  const { factors, population, outcomes, events } = config;
  return {
    ...config,
    question: config.question.trim(),
    proposition: config.proposition.trim(),
    context: config.context.trim(),
    model: config.model.trim(),
    providerId: optional(config.providerId),
    factors: factors.map((one) => ({ ...one, name: one.name.trim(), value: one.value.trim(), note: optional(one.note) })),
    population: {
      ...population,
      segments: population.segments.map((one) => ({ ...one, name: one.name.trim(), description: one.description.trim() })),
    },
    outcomes: outcomes.map((one) => ({
      ...one,
      prompt: one.prompt.trim(),
      options: one.kind === "choice" ? one.options.map((option) => option.trim()) : [],
      scaleMin: one.kind === "scale" ? (one.scaleMin ?? 0) : null,
      scaleMax: one.kind === "scale" ? (one.scaleMax ?? 10) : null,
      minLabel: optional(one.minLabel),
      maxLabel: optional(one.maxLabel),
    })),
    events: events.map((one) => ({ ...one, content: one.content.trim() })),
  };
}

/** Collects what is wrong, by input. */
function checker() {
  const found: FieldError[] = [];
  const need = (ok: boolean, field: string, message: string, reason: ErrorReason | null = null): void => {
    if (!ok) found.push({ field: `config.${field}`, message, reason });
  };
  return { found, need };
}

/** What is out of range, which even a draft may not be. `maxTemperature` is the engine's, unless a test has another. */
export function outOfRange(config: SimulationConfig, maxTemperature: number = LIMITS.temperature.max): FieldError[] {
  const { factors, population, outcomes, events } = config;
  const { found, need } = checker();
  const short = (text: string | null, max: number, field: string, what: string): void =>
    need([...(text ?? "")].length <= max, field, fill(words.tooLong, what, grouped(max)));
  const within = (value: number, min: number, max: number): boolean => value >= min && value <= max;

  short(config.question, 2_000, "question", "the question");
  short(config.proposition, 240, "proposition", "the statement");
  short(config.context, 200_000, "context", "the background");
  const { people, rounds, concurrency, share } = LIMITS;
  const leastActive = LIMITS.activeShare.min;
  need(within(population.size, people.min, people.max), "population.size", fill(words.people, people.min, people.max));
  need(within(config.rounds, 0, rounds.max), "rounds", fill(words.rounds, rounds.max));
  need(within(config.temperature, 0, maxTemperature), "temperature", fill(words.temperature, maxTemperature));
  need(within(config.concurrency, 1, concurrency.max), "concurrency", fill(words.concurrency, concurrency.max));
  need(within(config.activeShare, leastActive / 100, 1), "activeShare", fill(words.activeShare, leastActive));
  need(factors.length <= LIMITS.factors, "factors", fill(words.factors, LIMITS.factors));
  need(population.segments.length <= LIMITS.segments, "population.segments", fill(words.segments, LIMITS.segments));
  need(outcomes.length <= LIMITS.outcomes, "outcomes", fill(words.outcomes, LIMITS.outcomes));
  need(events.length <= LIMITS.events, "events", fill(words.events, LIMITS.events));
  factors.forEach((factor, i) => {
    short(factor.name, 120, `factors[${i}].name`, "the factor’s name");
    short(factor.value, 500, `factors[${i}].value`, "the factor’s value");
    short(factor.note, 1_000, `factors[${i}].note`, "the factor’s note");
  });
  population.segments.forEach((segment, i) => {
    short(segment.name, 80, `population.segments[${i}].name`, "the segment’s name");
    short(segment.description, 1_000, `population.segments[${i}].description`, "the description");
  });
  outcomes.forEach((outcome, i) => {
    short(outcome.prompt, 1_000, `outcomes[${i}].prompt`, "the question");
    outcome.options.forEach((option, j) => short(option, 200, `outcomes[${i}].options[${j}]`, "the option"));
    short(outcome.minLabel, 100, `outcomes[${i}].minLabel`, "the label");
    short(outcome.maxLabel, 100, `outcomes[${i}].maxLabel`, "the label");
  });
  events.forEach((event, i) => short(event.content, 2_000, `events[${i}].content`, "the event"));
  short(config.model, 200, "model", "the model name");
  need(!isKey(config.model), "model", words.keyAsModel, "looks_like_key");
  population.segments.forEach((segment, i) =>
    need(within(segment.share, share.min, share.max), `population.segments[${i}].share`, fill(words.share, share.max)),
  );
  return found;
}

/** What the fake takes for a pasted key. */
export const isKey = (text: string | null | undefined): boolean => /^sk-/.test(text ?? "");

/** What a setup still lacks to run on `provider`, which is `undefined` when it was deleted. */
export function missing(config: SimulationConfig, provider: Provider | undefined): FieldError[] {
  const { found, need } = checker();
  need(config.question !== "", "question", words.question);
  need(config.providerId !== null, "providerId", words.endpoint);
  config.factors.forEach((factor, i) => {
    need(factor.name !== "", `factors[${i}].name`, words.factorName);
    need(factor.value !== "", `factors[${i}].value`, words.factorValue);
  });
  const { segments } = config.population;
  const names = segments.map(({ name }) => name.toLowerCase());
  names.forEach((name, i) => {
    need(name !== "", `population.segments[${i}].name`, words.segmentName);
    need(name === "" || names.indexOf(name) === i, `population.segments[${i}].name`, words.segmentTwice);
  });
  const total = segments.reduce((sum, { share }) => sum + share, 0);
  need(segments.length === 0 || total > 0, "population.segments", words.noShare);
  config.outcomes.forEach(({ prompt, kind, options, scaleMin, scaleMax }, i) => {
    need(prompt !== "", `outcomes[${i}].prompt`, words.outcomePrompt);
    if (kind === "scale") need((scaleMin ?? 0) < (scaleMax ?? 10), `outcomes[${i}].scaleMax`, words.scale);
    if (kind !== "choice") return;
    const field = `outcomes[${i}].options`;
    need(options.length >= 2 && options.length <= LIMITS.options, field, fill(words.options, LIMITS.options));
    // The engine compares the words of two options. Spaces and capitals are what this needs of it.
    const keys = options.map((option) => oneLine(option).toLowerCase());
    const second = keys.findIndex((key, at) => keys.indexOf(key) < at);
    if (options.includes("")) need(false, field, words.optionText);
    else if (second >= 0) {
      const first = keys.indexOf(keys[second] ?? "");
      need(false, field, fill(words.optionsAlike, options[first] ?? "", options[second] ?? ""));
    }
  });
  config.events.forEach((event, i) => {
    need(event.content !== "", `events[${i}].content`, words.eventContent);
    const rounds = config.rounds === 0 ? words.eventWithoutRounds : fill(words.eventRound, config.rounds);
    need(event.round >= 1 && event.round <= config.rounds, `events[${i}].round`, rounds);
  });
  if (config.providerId !== null) {
    if (!provider) need(false, "providerId", words.endpointDeleted);
    else need(!!(config.model || provider.defaultModel), "model", words.model);
  }
  return found;
}

/** How many people each segment gets: its share of them, with those left over going to the largest remainders. */
function segmentSizes({ size, segments }: SimulationConfig["population"]): number[] {
  if (segments.length === 0) return [size];
  const total = segments.reduce((sum, { share }) => sum + share, 0);
  if (total <= 0) return segments.map(() => 0);
  const exact = segments.map(({ share }) => (share / total) * size);
  const sizes = exact.map(Math.floor);
  const left = size - sizes.reduce((sum, one) => sum + one, 0);
  const remainder = (at: number): number => (exact[at] ?? 0) % 1;
  const first = exact.map((_, at) => at).sort((a, b) => remainder(b) - remainder(a) || a - b).slice(0, left);
  return sizes.map((one, at) => one + (first.includes(at) ? 1 : 0));
}

function smallSegments(segments: Estimate["segments"]): string[] {
  const small = segments.filter(({ size }) => size < 3);
  const [only] = small;
  if (!only) return [];
  if (small.length > 1) return [fill(say.smallSegments, small.length)];
  const name = only.name ? `“${only.name}”` : fill(say.unnamedSegment, segments.indexOf(only) + 1);
  return [fill(say.smallSegment, name, only.size, only.size === 1 ? "person" : "people")];
}

/** What a run takes, and what keeps it from starting. */
export function estimateOf(config: SimulationConfig, problems: FieldError[]): Estimate {
  const { population, outcomes, events, stabilityCheck } = config;
  const people = population.size;
  const sizes = segmentSizes(population);
  const activePerRound = Math.min(Math.max(Math.round(config.activeShare * people), 1), people);
  let rounds = 0;
  for (let round = 1; round <= config.rounds; round++) {
    rounds += events.some((event) => event.round === round) ? people : activePerRound;
  }
  const lists = (items: number): number => Math.ceil(items / 40);
  const open = outcomes.filter(({ kind }) => kind === "open").length * lists(people);
  const breakdown = {
    prepare: 1,
    population: sizes.reduce((sum, size) => sum + Math.ceil(size / 8), 0),
    baseline: people,
    stability: stabilityCheck ? people : 0,
    rounds,
    finalPoll: config.rounds > 0 ? people : 0,
    themes: 1 + lists(people + Math.round(rounds * 0.6)) + open,
    report: 1,
  };
  const calls = Object.values(breakdown).reduce((sum, count) => sum + count, 0);
  const { prepare, baseline, stability, finalPoll, themes, report } = breakdown;
  const most = calls - themes + breakdown.population + 1 + lists(people + rounds) + open;

  const bytes = (text: string | null): number => encodeURIComponent(text ?? "").replace(/%../g, "_").length;
  const written = [
    ...config.factors.flatMap(({ name, value, note }) => [name, value, note]),
    ...outcomes.flatMap(({ prompt, options }) => [prompt, ...options]),
  ];
  const shared = Math.floor(written.reduce((sum, text) => sum + bytes(text), 0) / 4);
  const context = Math.floor(Math.min(bytes(config.context), MOST_CONTEXT) / 4);
  /** Calls of each step, with the tokens that one of them sends and gets. */
  const steps = [
    [prepare, 350 + context, 200],
    [breakdown.population, 650, 900],
    [baseline + stability, 650 + shared, 130],
    [rounds, 1150 + shared, 140],
    [finalPoll, 1100 + shared, 150],
    [themes, 2300, 350],
    [report, 2500, 900],
  ] as const;
  const segments = population.segments.map(({ id, name }, at) => ({ segmentId: id, name, size: sizes[at] ?? 0 }));
  return {
    calls,
    secondQuestionCalls: prepare + baseline + stability + rounds + finalPoll + report,
    maxCalls: 2 * most,
    promptTokens: steps.reduce((sum, [count, sent]) => sum + count * sent, 0),
    completionTokens: steps.reduce((sum, [count, , got]) => sum + count * got, 0),
    activePerRound,
    breakdown,
    segments,
    warnings: [
      ...smallSegments(segments),
      ...([...config.context].length > MOST_CONTEXT ? [fill(say.longBackground, grouped(MOST_CONTEXT))] : []),
    ],
    problems,
    ready: problems.length === 0,
  };
}

/** Where the statement of a setup comes from: the setup as it was then, and whether a model wrote it. */
export interface Origin {
  generated: boolean;
  question: string;
  factors: { id: string; name: string; value: string }[];
}
export const originOf = ({ proposition, question, factors }: SimulationConfig, generated: boolean): Origin => ({
  generated: generated && proposition !== "",
  question,
  factors: factors.map(({ id, name, value }) => ({ id, name, value })),
});

/** The numbers in a text. */
const amounts = (text: string): number[] => (text.match(/\d[\d,]*(\.\d+)?/g) ?? []).map((one) => Number(one.replace(/,/g, "")));
/** The factors whose value, as the statement has it, is another one now. */
function outdated(origin: Origin, { proposition, factors }: SimulationConfig): Origin["factors"] {
  return origin.factors.filter((known) => {
    const now = factors.find(({ id }) => id === known.id)?.value ?? "";
    const before = amounts(known.value);
    if (before.length === 0) {
      const says = (text: string): boolean => text.toLowerCase().includes(known.value.toLowerCase());
      return known.value.length > 3 && says(proposition) && !says(now);
    }
    const gone = before.filter((amount) => !amounts(now).includes(amount));
    return amounts(proposition).some((amount) => gone.includes(amount));
  });
}

/** The setup `after`, which takes the place of `before`, without a model's statement that no longer fits it. */
export function carryOver(
  before: SimulationConfig,
  origin: Origin,
  after: SimulationConfig,
): { config: SimulationConfig; origin: Origin } {
  if (after.proposition !== before.proposition) return { config: after, origin: originOf(after, false) };
  const other = oneLine(after.question) !== oneLine(before.question);
  if (!origin.generated || (!other && outdated(origin, after).length === 0)) return { config: after, origin };
  const cleared = { ...after, proposition: "" };
  return { config: cleared, origin: originOf(cleared, false) };
}

/** What to mind about the person's own statement, which stays as it is. */
export function statementWarnings(origin: Origin, config: SimulationConfig): string[] {
  const other = config.proposition !== "" && oneLine(origin.question) !== oneLine(config.question);
  return [
    ...(other ? [say.otherQuestion] : []),
    ...outdated(origin, config).map(({ name, value }) => fill(say.outdated, oneLine(value), oneLine(name))),
  ];
}
