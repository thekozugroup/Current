/**
 * How the engine turns answers into numbers and warnings, for the fake results: the same limits and the same
 * order as `crates/current-core/src/metrics`, so that no screen of a test shows what the app never would. The limits
 * that the interface has too are its own, so that `engine-run.test.ts` holds these to the engine as well.
 */
import type {
  AgentState,
  Band,
  Bands,
  Comparison,
  ComparisonCaveat,
  Decision,
  DecisionDelta,
  Factor,
  FactorDifference,
  MindsChanged,
  Moods,
  NotCompared,
  NotComparedReason,
  Outcome,
  Responses,
  ResponsesPair,
  Results,
  ScaleDelta,
  Score,
  Share,
  ShareDelta,
  SimulationConfig,
  Warning,
  WarningKind,
} from "../../src/api/types";
import { agreementSteps, NARROW_SPREAD, STANCE_LIMIT } from "../../src/viz/limits";
import { agreementNotes, comparison, mindsChanged, notCompared, oneLine, warnings } from "./engine-sentences";

/** To so many decimals. A half goes away from zero, and there is no zero with a minus. */
export function round(value: number, places = 4): number {
  const factor = 10 ** places;
  const rounded = (Math.sign(value) * Math.round(Math.abs(value) * factor)) / factor;
  return rounded === 0 ? 0 : rounded;
}
/** A part of a whole, 0 of nothing. */
export const ratio = (part: number, whole: number): number => (whole === 0 ? 0 : round(part / whole));
/** The mean, or null when there is nothing to average. */
export const meanOf = (values: number[]): number | null =>
  values.length === 0 ? null : values.reduce((sum, value) => sum + value, 0) / values.length;
/** The same rounded. */
export function average(values: number[], places = 4): number | null {
  const mean = meanOf(values);
  return mean === null ? null : round(mean, places);
}

/** The middle value, or null without any. */
export function median(values: number[]): number | null {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 1) return sorted[middle];
  return average(sorted.slice(Math.max(0, middle - 1), middle + 1));
}

/** How far values lie from their mean, or null without any. */
export function spreadOf(values: number[]): number | null {
  const middle = meanOf(values);
  return middle === null ? null : Math.sqrt(meanOf(values.map((value) => (value - middle) ** 2))!);
}

/** The values that are known. */
export const known = <T,>(values: (T | null | undefined)[]): T[] => values.filter((value) => value !== null && value !== undefined);

/** A mean of `n` values between 0 and 1. */
interface Mean {
  mean: number;
  variance: number;
  n: number;
}

/** The 97.5th percentile of the normal distribution. */
const Z = 1.959964;
/** Wilson's interval, with the variance of the values where they are not all 0 or 1. */
function intervalOf({ mean, variance, n }: Mean): [number, number] {
  const square = Z ** 2;
  const middle = mean + square / (2 * n);
  const half = Z * Math.sqrt(variance / n + square / (4 * n ** 2));
  return [Math.max(0, (middle - half) / (1 + square / n)), Math.min(1, (middle + half) / (1 + square / n))];
}
/** Newcombe's interval of how far the first mean is from the second. */
function differenceOf(first: Mean, second: Mean): [number, number] {
  const [[firstLow, firstHigh], [secondLow, secondHigh]] = [intervalOf(first), intervalOf(second)];
  const delta = first.mean - second.mean;
  return [
    Math.max(-1, delta - Math.hypot(first.mean - firstLow, secondHigh - second.mean)),
    Math.min(1, delta + Math.hypot(firstHigh - first.mean, second.mean - secondLow)),
  ];
}
const partOf = ({ count, total }: Pick<Share, "count" | "total">): Mean => {
  const mean = count / total;
  return { mean, variance: mean * (1 - mean), n: total };
};

/** A share with its interval. */
export function shareOf(count: number, total: number): Share {
  if (total === 0) return { count, total, share: 0, low: 0, high: 0 };
  const [low, high] = intervalOf(partOf({ count, total }));
  return { count, total, share: round(count / total), low: round(low), high: round(high) };
}

/** How far the second share is from the first. Without anyone on both sides there is no change. */
export const changeOf = (before: Share, after: Share): number | null =>
  before.total === 0 || after.total === 0 ? null : round(after.share - before.share);

export const bands: readonly Band[] = ["support", "neutral", "oppose"];
export const bandOf = (stance: number): Band => (stance > STANCE_LIMIT ? "support" : stance < -STANCE_LIMIT ? "oppose" : "neutral");
export function bandsOf(states: AgentState[]): Bands {
  const stances = known(states.map(({ stance }) => stance));
  const count = (band: Band) => shareOf(stances.filter((stance) => bandOf(stance) === band).length, stances.length);
  return { support: count("support"), neutral: count("neutral"), oppose: count("oppose"), meanStance: average(stances) };
}

const noScore = (inDoubt: boolean): Score => ({ score: null, label: "No clear answers", note: null, inDoubt });

export function consensusOf(states: AgentState[], doubtful: boolean): Score {
  const stances = known(states.map(({ stance }) => stance));
  const spread = spreadOf(stances);
  if (spread === null) return noScore(doubtful);
  const score = Math.max(0, 1 - spread);
  const step = [...agreementSteps].reverse().find(({ from }) => score >= from)!;
  const note = stances.length < 2 ? agreementNotes.onePerson : step === agreementSteps.at(-1) && !doubtful ? agreementNotes.veryHigh : null;
  return { score: round(score), label: step.word, note, inDoubt: doubtful };
}

export function polarizationOf(states: AgentState[], doubtful: boolean): Score {
  const stances = known(states.map(({ stance }) => stance));
  if (stances.length === 0) return noScore(doubtful);
  const camp = (band: Band) => stances.filter((stance) => bandOf(stance) === band);
  const [support, oppose] = [camp("support"), camp("oppose")];
  // One camp alone is no split.
  const distance = support.length > 0 && oppose.length > 0 ? meanOf(support)! - meanOf(oppose)! : 0;
  const shareOfCamp = (own: number[]): number => shareOf(own.length, stances.length).share;
  const score = Math.min(1, 2 * shareOfCamp(support) * shareOfCamp(oppose) * distance);
  return { score: round(score), label: score < 0.1 ? "Low" : score < 0.3 ? "Some" : score < 0.6 ? "High" : "Two camps", note: null, inDoubt: doubtful };
}

export const sentimentLabel = (mean: number): string =>
  mean <= -0.6 ? "Very negative" : mean <= -0.2 ? "Negative" : mean < 0.2 ? "Mixed" : mean < 0.6 ? "Positive" : "Very positive";

/** People by how they feel, with the limits of the label. */
export function moodsOf(states: AgentState[]): Moods | null {
  const felt = known(states.map(({ sentiment }) => sentiment));
  if (felt.length === 0) return null;
  const share = (is: (sentiment: number) => boolean) => shareOf(felt.filter(is).length, felt.length);
  return { positive: share((one) => one >= 0.2), neutral: share((one) => Math.abs(one) < 0.2), negative: share((one) => one <= -0.2) };
}

/** What came back from someone: null when they did not reply, undefined when the run ended before it asked them. */
export type Answer = AgentState | null | undefined;
/** One answer of everyone, in the order of the people. */
export type Answers = readonly Answer[];

/** The views on both sides of a time, of everyone who had a clear one at both. */
const pairsOf = (before: Answers, after: Answers): { from: Band; to: Band }[] =>
  before.flatMap((state, index) => {
    const [from, to] = [state?.stance ?? null, after[index]?.stance ?? null];
    return from === null || to === null ? [] : [{ from: bandOf(from), to: bandOf(to) }];
  });

/** Whose view changed between two answers, against how many changed when they were asked `again`. */
export function mindsChangedOf(first: Answers, again: Answers, latest: Answers, doubtful: boolean): MindsChanged | null {
  const pairs = pairsOf(first, latest);
  if (pairs.length === 0) return null;
  const moved = (all: { from: Band; to: Band }[]) => shareOf(all.filter(({ from, to }) => from !== to).length, all.length);
  const [changed, twice] = [moved(pairs), moved(pairsOf(first, again))];
  const noise = twice.total === 0 ? null : twice;
  const [low, high] = noise ? differenceOf(partOf(changed), partOf(noise)) : [0, 0];
  const larger = low > 0;
  const count = (from: Band, to: Band) => pairs.filter((pair) => pair.from === from && pair.to === to).length;
  return {
    changed,
    noise,
    overNoise: noise && { delta: round(changed.count / changed.total - noise.count / noise.total), low: round(low), high: round(high) },
    detectable: noise && larger && !doubtful,
    inDoubt: doubtful,
    flows: bands.flatMap((from) => bands.map((to) => ({ from, to, count: count(from, to) }))),
    note:
      changed.count === 0
        ? mindsChanged.none
        : larger && doubtful
          ? mindsChanged.inDoubt
          : noise
            ? mindsChanged.againstNoise(noise.count, noise.total, larger)
            : mindsChanged.notAskedTwice,
  };
}

/** Which way more of those who moved went than a fair coin would explain, or 0. */
function directionOf(moves: number[]): -1 | 0 | 1 {
  const [up, down] = [moves.filter((by) => by > 1e-9).length, moves.filter((by) => by < -1e-9).length];
  let [term, chance] = [2 ** -(up + down), 0];
  for (let heads = 0; heads <= Math.min(up, down); heads++) {
    chance += term;
    term *= (up + down - heads) / (heads + 1);
  }
  return 2 * chance >= 0.05 ? 0 : up > down ? 1 : -1;
}

/** A poll or round that gives the result, with both first answers of the same people. */
export interface Asked {
  first: Answers;
  again: Answers;
  latest: Answers;
}

/** Whether a change is more than answers that vary: it holds against either of the two first answers. Null without the second. */
export function beyondNoise({ first, again, latest }: Asked, change: number | null, doubtful: boolean, value: (state: AgentState) => number | null): boolean | null {
  if (change === null) return null;
  const since = (before: Answers): number[] =>
    latest.flatMap((state, index) => {
      const earlier = before[index];
      const [from, to] = [earlier && value(earlier), state && value(state)];
      return from == null || to == null ? [] : [to - from];
    });
  const twice = since(again);
  if (twice.length === 0) return null;
  const way = directionOf(since(first));
  return way === directionOf(twice) && way * change > 0 && !doubtful;
}

/** Whether so many are missing that the others cannot speak for all. */
export const isMany = (missing: number, all: number): boolean => missing > 0 && missing * 10 >= all;

/**
 * Who is behind a number, of everyone it was for. It is in doubt when a tenth of them are missing, or as many as lie
 * between the two counts that are compared.
 */
export function responsesOf(clear: number, unclear: number, noReply: number, notReached = 0, gap = Infinity): Responses {
  const asked = clear + unclear + noReply;
  const missing = unclear + noReply + notReached;
  return { asked, clear, unclear, noReply, notReached, inDoubt: isMany(missing, asked + notReached) || (missing > 0 && missing >= gap) };
}
/** Who is in no number, and everyone it was for. */
const missingFrom = ({ asked, clear, notReached }: Responses): number => asked + notReached - clear;

/** How far the first count is ahead of the second. */
export function leadOf(counts: number[]): number {
  const [first, second] = [...counts].sort((a, b) => b - a);
  return second === undefined ? Infinity : first - second;
}

/** The place of the one option that most people chose. Null when several share it, and when nobody chose. */
export function leaderOf(counts: number[]): number | null {
  const most = Math.max(0, ...counts);
  return most > 0 && counts.filter((count) => count === most).length === 1 ? counts.indexOf(most) : null;
}

/** How many people gave each answer on a scale: one column for each whole number of a short one, and ten equal ones otherwise. */
export function histogramOf(values: number[], min: number, max: number): { from: number; to: number; count: number }[] {
  const whole = Number.isInteger(min) && Number.isInteger(max) && max - min <= 20 && max - min > 2;
  const [columns, width] = [whole ? max - min + 1 : 10, whole ? 1 : (max - min) / 10];
  // 0.6 / 0.2 is a little less than 3.
  const columnOf = (value: number): number => (whole ? Math.round(value - min) : Math.floor((value - min) / width + 1e-9));
  const columnsOf = values.map((value) => Math.min(columns - 1, Math.max(0, columnOf(value))));
  return Array.from({ length: columns }, (_, at) => ({
    from: round(min + width * at),
    to: round(min + width * (whole ? at : at + 1)),
    count: columnsOf.filter((one) => one === at).length,
  }));
}

/** The runs of three words in a text. A shorter one is one run. */
function trigrams(text: string): Set<string> {
  const words = text.split(/[^\p{Alphabetic}\p{N}']+/u).filter(Boolean).map((word) => word.toLowerCase());
  if (words.length === 0) return new Set();
  return new Set(words.length < 3 ? [words.join(" ")] : words.slice(2).map((_, at) => words.slice(at, at + 3).join(" ")));
}
/** What part of the texts nearly repeats an earlier one. */
export function repeatedShare(texts: string[]): number {
  const all = texts.map(trigrams);
  const alike = (a: Set<string>, b: Set<string>): boolean => {
    const shared = [...a].filter((words) => b.has(words)).length;
    return shared > 0 && shared / (a.size + b.size - shared) >= 0.6;
  };
  const repeats = all.filter((own, at) => all.slice(0, at).some((earlier) => alike(own, earlier))).length;
  return texts.length === 0 ? 0 : repeats / texts.length;
}

/** What the polls of a run asked in all, and what came back. */
export interface Polled {
  /** Answers that came back, in the polls and the rounds. */
  replies: number;
  points: number;
  unclear: number;
  /** People who answered the final poll. */
  polled: number;
  discussion: boolean;
}

/** One warning for how people feel, their emotion and their confidence. */
function missingMood({ sentiment, reliability }: Results): Warning[] {
  const asked: [string, Responses | null][] = [
    ["mood", sentiment.responses],
    ["emotion", sentiment.emotionResponses],
    ["confidence", reliability.confidenceResponses],
  ];
  const doubted = asked.flatMap(([name, responses]) => (responses?.inDoubt ? [{ name, responses }] : []));
  if (doubted.length === 0) return [];
  const names = doubted.map(({ name }) => name);
  const list = [names.slice(0, -1).join(", "), names.at(-1)!].filter(Boolean).join(" or ");
  const most = doubted.map(({ responses }) => responses).reduce((one, other) => (missingFrom(other) >= missingFrom(one) ? other : one));
  const message = doubted.every(({ responses }) => responses.clear === 0)
    ? warnings.nobodyFelt(list)
    : warnings.someFelt(missingFrom(most), most.asked + most.notReached, list, names.length > 1);
  return [{ kind: "missingMood", message, outcomeId: null, unusable: false }];
}

/** Every question of the last poll whose missing people could change its reading. */
function missingAnswers(results: Results): Warning[] {
  const { support, decisions } = results;
  const found: Warning[] = [];
  const add = (message: string, outcomeId: string | null) => found.push({ kind: "missingAnswers", message, outcomeId, unusable: false });
  const { asked, clear, notReached, inDoubt } = support.responses;
  const onStatement = (): string => {
    if (clear === 0) return warnings.nobodyOnStatement;
    return notReached > 0 ? warnings.someLateOnStatement(asked - clear, asked, notReached) : warnings.someOnStatement(asked - clear, asked);
  };
  if (inDoubt) add(onStatement(), null);
  for (const { kind, prompt, outcomeId, responses } of decisions) {
    if (!responses?.inDoubt) continue;
    const { asked: all, clear: read, notReached: late } = responses;
    const some = (): string =>
      late > 0 ? warnings.someLateOnQuestion(all - read, all, late, prompt, kind === "scale") : warnings.someOnQuestion(all - read, all, prompt, kind === "scale");
    add(read === 0 ? warnings.nobodyOnQuestion(prompt) : some(), outcomeId);
  }
  return [...found, ...missingMood(results)];
}

/** What makes the results of a run doubtful: first what concerns all of them, then its questions, then the rest. */
export function warningsOf(results: Results, asked: Polled): Warning[] {
  const { reliability, support, decisions, status } = results;
  const found: Warning[] = [];
  const add = (kind: WarningKind, message: string) => found.push({ kind, message, outcomeId: null, unusable: kind === "copiedExample" || kind === "lowCoverage" });
  if ((status === "failed" || status === "cancelled") && results.finalSource !== "poll") {
    add("incomplete", asked.polled > 0 ? warnings.smallPoll : asked.discussion ? warnings.noPoll : warnings.endedEarly);
  }
  if (reliability.copiedExamples >= 2 && reliability.copiedExamples * 10 >= asked.replies) {
    add("copiedExample", warnings.copiedExample(reliability.copiedExamples, asked.replies));
  }
  if (status !== "running" && reliability.coverage < 0.8) {
    add("lowCoverage", warnings.lowCoverage(reliability.answered, reliability.planned));
  }
  found.push(...missingAnswers(results));
  if (asked.unclear * 20 > asked.points) add("unclearAnswers", warnings.unclearAnswers(asked.unclear, asked.points));
  const inPoll = reliability.failedPollRate ?? 0;
  if (reliability.failedCallRate > 0.1 || inPoll > 0.1) {
    add("failedCalls", warnings.failedCalls(reliability.failedCallRate, inPoll, asked.discussion));
  }
  const first = support.baselineResponses;
  if (reliability.baselineSpread !== null && reliability.baselineSpread < NARROW_SPREAD && first.clear >= 2 && !first.inDoubt) {
    add("lowSpread", warnings.lowSpread);
  }
  for (const decision of decisions) {
    if (decision.kind !== "choice" || decision.responses?.inDoubt) continue;
    const top = decision.options.find(({ latest }) => latest && latest.total >= 2 && latest.share >= 0.95);
    if (top) add("nearUnanimous", warnings.nearUnanimous(top.option, decision.prompt));
  }
  if (reliability.repeatedPosts > 0.2) add("repetitivePosts", warnings.repeatedPosts(reliability.repeatedPosts));
  if (results.mindsChanged?.detectable === false && results.mindsChanged.changed.count > 0) add("withinNoise", warnings.withinNoise);
  if (status === "completed") {
    const missing = [...(results.themes.items.length === 0 ? ["themes"] : []), ...(results.report ? [] : ["the written report"])];
    if (missing.length > 0) add("missingAnalysis", warnings.missingAnalysis(missing.join(" or ")));
  }
  const { posts, replies } = results.engagement;
  const { unsortedPosts } = results.themes;
  if (unsortedPosts > 0) add("unsortedText", warnings.unsortedPosts(unsortedPosts, posts + replies));
  for (const decision of decisions) {
    if (decision.kind !== "open" || decision.unsorted === 0) continue;
    const message = warnings.unsortedAnswers(decision.unsorted, decision.answered, decision.prompt);
    found.push({ kind: "unsortedText", message, outcomeId: decision.outcomeId, unusable: false });
  }
  return found;
}

const inDoubt = ({ a, b }: ResponsesPair): boolean => !!a?.inDoubt || !!b?.inDoubt;

/** What holds for every difference between two runs. */
interface Sides {
  /** A run stopped early, or has no final poll. */
  partial: boolean;
  /** A run's result should not be used at all. */
  unusable: boolean;
}
const doubted = (sides: Sides, responses: ResponsesPair): boolean => sides.unusable || inDoubt(responses);
const caveatOf = ({ partial }: Sides, responses: ResponsesPair): ComparisonCaveat | null =>
  inDoubt(responses) ? "missingAnswers" : partial ? "partialRun" : null;

function deltaOf(a: Share, b: Share, doubtful: boolean): ShareDelta {
  if (a.total === 0 || b.total === 0) return { a, b, delta: null, low: null, high: null, clear: false };
  const [low, high] = differenceOf(partOf(b), partOf(a));
  const delta = b.count / b.total - a.count / a.total;
  return { a, b, delta: round(delta), low: round(low), high: round(high), clear: !doubtful && (low > 0 || high < 0) };
}

type Scale = Extract<Decision, { kind: "scale" }>;

function scaleDeltaOf(a: Scale, b: Scale, sides: Sides): ScaleDelta {
  const { prompt, min, max, decimals } = a;
  const responses = { a: a.responses, b: b.responses };
  const found = { prompt, min, max, decimals, a: a.mean, b: b.mean, responses, caveat: caveatOf(sides, responses) };
  if (a.exactMean === null || b.exactMean === null) return { ...found, delta: null, low: null, high: null, clear: false };
  const part = ({ exactMean, spread, answered }: Scale): Mean => ({
    mean: (exactMean! - min) / (max - min),
    variance: (spread! / (max - min)) ** 2,
    n: answered,
  });
  const [low, high] = differenceOf(part(b), part(a));
  const delta = round(b.exactMean - a.exactMean, decimals);
  const end = (at: number): number => round(at * (max - min), decimals + 1);
  return { ...found, delta, low: end(low), high: end(high), clear: !doubted(sides, responses) && delta !== 0 && (low > 0 || high < 0) };
}

/** Whether two texts are the same to a reader. */
const same = (a: string, b: string): boolean => oneLine(a) === oneLine(b);

/** Every question of both runs, compared or with the reason why not. */
function questionsOf(first: Results, second: Results, sides: Sides): Pick<Comparison, "decisions" | "scales" | "notCompared"> {
  const [decisions, scales, left]: [DecisionDelta[], ScaleDelta[], NotCompared[]] = [[], [], []];
  // Each question has one partner, also when a question is asked twice.
  const others = [...second.decisions];
  const partnerOf = (mine: Decision): Decision | undefined => {
    const asked = others.filter(({ prompt }) => same(prompt, mine.prompt));
    const partner = asked.find(({ kind }) => kind === mine.kind) ?? asked[0];
    return partner && others.splice(others.indexOf(partner), 1)[0];
  };
  for (const mine of first.decisions) {
    const other = partnerOf(mine);
    const leaveOut = (reason: NotComparedReason) => left.push(notCompared(mine.prompt, reason));
    if (!other) leaveOut("onlyInFirst");
    else if (mine.kind === "open" && other.kind === "open") leaveOut("open");
    else if (mine.kind === "choice" && other.kind === "choice") {
      if (!mine.responses || !other.responses) {
        leaveOut("noFinalPoll");
        continue;
      }
      const responses = { a: mine.responses, b: other.responses };
      const options = mine.options.flatMap(({ option, latest }) => {
        const theirs = other.options.find((one) => same(one.option, option))?.latest;
        return latest && theirs ? [{ option, change: deltaOf(latest, theirs, doubted(sides, responses)) }] : [];
      });
      if (options.length < Math.max(mine.options.length, other.options.length)) leaveOut("differentOptions");
      if (options.length > 0) decisions.push({ prompt: mine.prompt, options, responses, caveat: caveatOf(sides, responses) });
    } else if (mine.kind === "scale" && other.kind === "scale") {
      if (mine.min !== other.min || mine.max !== other.max) leaveOut("differentScale");
      else if (mine.responses && other.responses) scales.push(scaleDeltaOf(mine, other, sides));
      else leaveOut("noFinalPoll");
    } else leaveOut("differentKind");
  }
  return { decisions, scales, notCompared: [...left, ...others.map(({ prompt }) => notCompared(prompt, "onlyInSecond"))] };
}

/** One run of a comparison: what was asked, and what came out. */
export interface Compared {
  id: string;
  config: SimulationConfig;
  results: Results;
}

/** The ends of a scale, which a setup can leave out. */
export const rangeOf = ({ scaleMin, scaleMax }: Outcome): [min: number, max: number] => [scaleMin ?? 0, scaleMax ?? 10];

/** What an outcome asks. Its id does not matter. */
function askedBy(outcome: Outcome): unknown[] {
  const { kind, prompt, options, minLabel, maxLabel } = outcome;
  return [kind, oneLine(prompt), options.map(oneLine), kind === "scale" ? rangeOf(outcome) : [], oneLine(minLabel ?? ""), oneLine(maxLabel ?? "")];
}

/** What differs between two setups besides the factors and the seed. */
function otherDifferences(a: SimulationConfig, b: SimulationConfig): string[] {
  const parts: [string, (config: SimulationConfig) => unknown][] = [
    ["Question", ({ question }) => oneLine(question)],
    ["Statement", ({ proposition }) => oneLine(proposition)],
    ["Background", ({ context }) => oneLine(context)],
    ["Number of people", ({ population }) => population.size],
    ["Segments", ({ population }) => population.segments.map(({ name, description, share }) => [oneLine(name), oneLine(description), share])],
    ["Outcomes", ({ outcomes }) => outcomes.map(askedBy)],
    // Only the order within a round matters.
    ["Events", ({ events }) => [...events].sort((one, other) => one.round - other.round).map(({ round, content }) => [round, oneLine(content)])],
    ["Rounds", ({ rounds }) => rounds],
    ["People active in each round", ({ activeShare }) => activeShare],
    ["Temperature", ({ temperature }) => temperature],
    ["First answers asked twice", ({ stabilityCheck }) => stabilityCheck],
    ["Endpoint", ({ providerId }) => providerId],
    ["Model", ({ model }) => model],
  ];
  return parts.filter(([, of]) => JSON.stringify(of(a)) !== JSON.stringify(of(b))).map(([name]) => name);
}

/** The factors that differ, and whether those of both runs come in another order. */
function factorDifferences(mine: readonly Factor[], theirs: readonly Factor[]): { factors: FactorDifference[]; reordered: boolean } {
  const noteText = ({ note }: Factor): string => oneLine(note ?? "");
  const full = (factor: Factor): string => (noteText(factor) === "" ? factor.value : `${factor.value} (${noteText(factor)})`);
  // Each factor has one partner, also when a name is used twice.
  const left = [...theirs];
  const order: number[] = [];
  const factors = mine.flatMap((factor): FactorDifference[] => {
    const { name, value } = factor;
    const other = left.find((one) => same(one.name, name));
    if (!other) return [{ name, a: value, b: null }];
    left.splice(left.indexOf(other), 1);
    order.push(theirs.indexOf(other));
    if (noteText(factor) !== noteText(other)) return [{ name, a: full(factor), b: full(other) }];
    return same(value, other.value) ? [] : [{ name, a: value, b: other.value }];
  });
  return {
    factors: [...factors, ...left.map(({ name, value }) => ({ name, a: null, b: value }))],
    reordered: order.some((at, index) => index > 0 && at < order[index - 1]),
  };
}

type Found = Omit<Comparison, "a" | "b" | "seeds" | "caveat" | "note">;

function noteOf(a: Compared, b: Compared, found: Found): string {
  const [first, second] = [a.results, b.results];
  const sameSeed = a.config.seed !== null && a.config.seed === b.config.seed;
  const { factors, support, supportResponses, unusable, chanceNote } = found;
  const sameSource = first.finalSource === second.finalSource;
  const polled = sameSource && first.finalSource === "poll";
  const finished = [first, second].map(({ status }) => status === "completed");
  const opening = (): string => {
    if (found.otherDifferences.length > 0) return comparison.moreThanFactors;
    if (factors.length === 0) {
      if (!polled || finished.includes(false)) return comparison.sameSetupUnfinished;
      return sameSeed ? comparison.sameSetupAndSeed : comparison.sameSetup;
    }
    if (factors.length > 1) return comparison.severalFactors;
    if (!sameSource) return comparison.differentPoints;
    if (support.delta === null) return comparison.nobodyClear(support.a.total === 0 && support.b.total === 0 ? "either side" : "one side");
    if (unusable.a || unusable.b || inDoubt(supportResponses)) return comparison.inDoubt;
    return support.clear ? comparison.clear : comparison.maybeChance;
  };
  const note = [...(unusable.a || unusable.b ? [comparison.unusable(unusable.a, unusable.b)] : []), opening()];
  if (!polled) note.push(comparison.sources(first.finalSource, second.finalSource));
  const inSupport = support.delta !== null && inDoubt(supportResponses);
  const prompts = [
    ...found.decisions.filter(({ options }) => options.some(({ change }) => change.delta !== null)),
    ...found.scales.filter(({ delta }) => delta !== null),
  ].flatMap(({ prompt, responses }) => (inDoubt(responses) ? [prompt] : []));
  if (inSupport || prompts.length > 0) note.push(comparison.missing(inSupport, prompts));
  if (!finished[0] && !finished[1]) note.push(comparison.neitherCompleted);
  else if (!finished[0] || !finished[1]) note.push(comparison.notCompleted(finished[0] ? "second" : "first"));
  if (chanceNote !== null) note.push(chanceNote);
  return note.join(" ");
}

/** The second run against the first. */
export function compareRuns(a: Compared, b: Compared): Comparison {
  const [first, second] = [a.results, b.results];
  const isUnusable = ({ reliability }: Results): boolean => reliability.warnings.some((warning) => warning.unusable);
  const unusable = { a: isUnusable(first), b: isUnusable(second) };
  const sides: Sides = {
    partial: [first, second].some(({ status, finalSource }) => status !== "completed" || finalSource === "lastRound"),
    unusable: unusable.a || unusable.b,
  };
  const supportResponses = { a: first.support.responses, b: second.support.responses };
  const support = deltaOf(first.support.latest.support, second.support.latest.support, doubted(sides, supportResponses));
  const questions = questionsOf(first, second, sides);
  const { factors, reordered } = factorDifferences(a.config.factors, b.config.factors);
  const compared = [support, ...questions.decisions.flatMap(({ options }) => options.map(({ change }) => change)), ...questions.scales];
  const differences = compared.filter(({ delta }) => delta !== null).length;
  const chance = [comparison.chance, ...(differences > 1 ? [comparison.chanceOfMany(differences)] : [])].join(" ");
  const chanceNote = compared.some(({ clear }) => clear) ? chance : null;
  const found: Found = {
    factors,
    otherDifferences: [...otherDifferences(a.config, b.config), ...(reordered ? ["Order of factors"] : [])],
    support,
    supportResponses,
    unusable,
    differences,
    chanceNote,
    ...questions,
  };
  return {
    a: a.id,
    b: b.id,
    seeds: { a: a.config.seed, b: b.config.seed },
    caveat: caveatOf(sides, supportResponses),
    note: noteOf(a, b, found),
    ...found,
  };
}
