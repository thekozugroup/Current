/**
 * How the engine turns answers into numbers and warnings, for the fake results: the same limits and the same
 * order as `crates/current-core/src/metrics`, so that no screen of a test shows what the app never would.
 */
import type {
  AgentState,
  Band,
  Bands,
  Comparison,
  ComparisonCaveat,
  Factor,
  MindsChanged,
  Moods,
  Outcome,
  Responses,
  ResponsesPair,
  Results,
  Score,
  Share,
  ShareDelta,
  SimulationConfig,
  Warning,
  WarningKind,
} from "../../src/api/types";
import { agreementNotes, comparison, mindsChanged, warnings } from "./engine-sentences";

/** A segment with fewer people than this shows counts in place of percentages. */
export const SMALL_SEGMENT = 10;

export const round = (value: number, places = 4): number => Number(value.toFixed(places));
/** A rounded mean, or null when there is nothing to average. */
export const average = (values: number[], places = 4): number | null =>
  values.length === 0 ? null : round(values.reduce((sum, value) => sum + value, 0) / values.length, places);

/** The middle value, or null without any. */
export function median(values: number[]): number | null {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 1) return sorted[middle];
  return average(sorted.slice(Math.max(0, middle - 1), middle + 1));
}

/** How far values lie from their mean, or null without any. */
export function spreadOf(values: number[]): number | null {
  if (values.length === 0) return null;
  const middle = values.reduce((sum, value) => sum + value, 0) / values.length;
  return Math.sqrt(values.reduce((sum, value) => sum + (value - middle) ** 2, 0) / values.length);
}

/** The values that are known. */
export const known = <T,>(values: (T | null | undefined)[]): T[] => values.filter((value) => value !== null && value !== undefined);

/** A share with its Wilson interval. */
export function shareOf(count: number, total: number): Share {
  if (total === 0) return { count, total, share: 0, low: 0, high: 0 };
  const share = count / total;
  const square = 1.96 ** 2;
  const middle = (share + square / (2 * total)) / (1 + square / total);
  const half = (1.96 * Math.sqrt((share * (1 - share)) / total + square / (4 * total ** 2))) / (1 + square / total);
  return { count, total, share, low: Math.max(0, middle - half), high: Math.min(1, middle + half) };
}

/** How far the second share is from the first. Without anyone on both sides there is no change. */
export const changeOf = (before: Share, after: Share): number | null =>
  before.total === 0 || after.total === 0 ? null : round(after.share - before.share);

export const bands: readonly Band[] = ["support", "neutral", "oppose"];
export const bandOf = (stance: number): Band => (stance > 0.2 ? "support" : stance < -0.2 ? "oppose" : "neutral");
export function bandsOf(states: AgentState[]): Bands {
  const stances = known(states.map(({ stance }) => stance));
  const count = (band: Band) => shareOf(stances.filter((stance) => bandOf(stance) === band).length, stances.length);
  return { support: count("support"), neutral: count("neutral"), oppose: count("oppose"), meanStance: average(stances) };
}

const noScore: Score = { score: null, label: "No clear answers", note: null };

export function consensusOf(states: AgentState[], doubtful: boolean): Score {
  const stances = known(states.map(({ stance }) => stance));
  const spread = spreadOf(stances);
  if (spread === null) return noScore;
  const score = Math.max(0, 1 - spread);
  const label = score >= 0.8 ? "Strong agreement" : score >= 0.6 ? "Broad agreement" : score >= 0.4 ? "Mixed views" : "Divided";
  const note = stances.length < 2 ? agreementNotes.onePerson : score >= 0.8 && !doubtful ? agreementNotes.veryHigh : null;
  return { score: round(score), label, note };
}

export function polarizationOf(states: AgentState[]): Score {
  const stances = known(states.map(({ stance }) => stance));
  if (stances.length === 0) return noScore;
  const camp = (band: Band) => stances.filter((stance) => bandOf(stance) === band);
  const [support, oppose] = [camp("support"), camp("oppose")];
  // One camp alone is no split.
  const distance = support.length > 0 && oppose.length > 0 ? average(support)! - average(oppose)! : 0;
  const score = Math.min(1, 2 * (support.length / stances.length) * (oppose.length / stances.length) * distance);
  return { score: round(score), label: score < 0.1 ? "Low" : score < 0.3 ? "Some" : score < 0.6 ? "High" : "Two camps", note: null };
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

/** Whose view changed between two answers, against how many changed when they were asked twice. */
export function mindsChangedOf(pairs: { from: Band; to: Band }[], changedTwice: number): MindsChanged | null {
  if (pairs.length === 0) return null;
  const changed = shareOf(pairs.filter(({ from, to }) => from !== to).length, pairs.length);
  const noise = shareOf(changedTwice, pairs.length);
  const detectable = changed.share > noise.share;
  const count = (from: Band, to: Band) => pairs.filter((pair) => pair.from === from && pair.to === to).length;
  return {
    changed,
    noise,
    detectable,
    flows: bands.flatMap((from) => bands.map((to) => ({ from, to, count: count(from, to) }))),
    note: !detectable
      ? mindsChanged.withinNoise
      : noise.count === 0
        ? mindsChanged.noNoise(noise.total)
        : mindsChanged.someNoise(noise.count, noise.total),
  };
}

/**
 * Who is behind a number, of everyone who was asked. It is in doubt when a tenth of them are missing, or as many
 * as lie between the two counts that are compared.
 */
export function responsesOf(clear: number, unclear: number, noReply: number, gap = Infinity): Responses {
  const missing = unclear + noReply;
  const asked = clear + missing;
  return { asked, clear, unclear, noReply, inDoubt: missing > 0 && (missing * 10 >= asked || missing >= gap) };
}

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

/** What the polls of a run asked in all, and what came back. */
export interface Asked {
  points: number;
  unclear: number;
  discussion: boolean;
}

/** Every question of the last poll whose missing people could change its reading. */
function missingAnswers({ support, decisions }: Results): Warning[] {
  const found: Warning[] = [];
  const add = (message: string, outcomeId: string | null) => found.push({ kind: "missingAnswers", message, outcomeId });
  const { asked, clear, inDoubt } = support.responses;
  if (inDoubt) add(clear === 0 ? warnings.nobodyOnStatement : warnings.someOnStatement(asked - clear, asked), null);
  for (const { kind, prompt, outcomeId, responses } of decisions) {
    if (!responses?.inDoubt) continue;
    const missing = responses.asked - responses.clear;
    add(
      responses.clear === 0 ? warnings.nobodyOnQuestion(prompt) : warnings.someOnQuestion(missing, responses.asked, prompt, kind === "scale"),
      outcomeId,
    );
  }
  return found;
}

/** What makes the results of a run doubtful: first what concerns all of them, then its questions, then the rest. */
export function warningsOf(results: Results, asked: Asked): Warning[] {
  const { reliability, support, decisions, status } = results;
  const found: Warning[] = [];
  const add = (kind: WarningKind, message: string) => found.push({ kind, message, outcomeId: null });
  if ((status === "failed" || status === "cancelled") && results.finalSource !== "poll") {
    add("incomplete", asked.discussion ? warnings.noPoll : warnings.endedEarly);
  }
  found.push(...missingAnswers(results));
  if (status !== "running" && reliability.coverage < 0.8) {
    add("lowCoverage", warnings.lowCoverage(reliability.answered, reliability.planned));
  }
  if (asked.unclear * 20 > asked.points) add("unclearAnswers", warnings.unclearAnswers(asked.unclear, asked.points));
  const inPoll = reliability.failedPollRate ?? 0;
  if (reliability.failedCallRate > 0.1 || inPoll > 0.1) {
    add("failedCalls", warnings.failedCalls(reliability.failedCallRate, inPoll, asked.discussion));
  }
  const first = support.baselineResponses;
  if (reliability.baselineSpread !== null && reliability.baselineSpread < 0.15 && first.clear >= 2 && !first.inDoubt) {
    add("lowSpread", warnings.lowSpread);
  }
  for (const decision of decisions) {
    if (decision.kind !== "choice" || decision.responses?.inDoubt) continue;
    const top = decision.options.find(({ latest }) => latest && latest.total >= 2 && latest.share >= 0.95);
    if (top) add("nearUnanimous", warnings.nearUnanimous(top.option, decision.prompt));
  }
  if (results.mindsChanged?.detectable === false) add("withinNoise", warnings.withinNoise);
  if (status === "completed" && results.themes.items.length === 0 && !results.report) add("missingAnalysis", warnings.missingAnalysis);
  return found;
}

const inDoubt = ({ a, b }: ResponsesPair): boolean => !!a?.inDoubt || !!b?.inDoubt;

function deltaOf(a: Share, b: Share, behind: ResponsesPair): ShareDelta {
  if (a.total === 0 || b.total === 0) return { a, b, delta: null, low: null, high: null, clear: false };
  const delta = b.share - a.share;
  const low = delta - Math.hypot(b.share - b.low, a.high - a.share);
  const high = delta + Math.hypot(b.high - b.share, a.share - a.low);
  return { a, b, delta: round(delta), low: round(low), high: round(high), clear: !inDoubt(behind) && (low > 0 || high < 0) };
}

/** One run of a comparison: what was asked, and what came out. */
export interface Compared {
  id: string;
  config: SimulationConfig;
  results: Results;
}

/** What differs between two setups besides the factors, of the parts that the fake varies. */
function otherDifferences(a: SimulationConfig, b: SimulationConfig): string[] {
  const parts: [string, (config: SimulationConfig) => unknown][] = [
    ["Number of people", ({ population }) => population.size],
    ["Segments", ({ population }) => population.segments],
    ["Outcomes", ({ outcomes }) => outcomes.map(({ id, ...outcome }: Outcome) => outcome)],
    ["Events", ({ events }) => events.map(({ round, content }) => [round, content])],
    ["Rounds", ({ rounds }) => rounds],
  ];
  return parts.filter(([, of]) => JSON.stringify(of(a)) !== JSON.stringify(of(b))).map(([name]) => name);
}

function noteOf(first: Results, second: Results, found: Pick<Comparison, "factors" | "otherDifferences" | "support" | "supportResponses" | "decisions">): string {
  const { factors, support, supportResponses } = found;
  const sameSource = first.finalSource === second.finalSource;
  const polled = sameSource && first.finalSource === "poll";
  const finished = [first, second].map(({ status }) => status === "completed");
  const opening = (): string => {
    if (found.otherDifferences.length > 0) return comparison.moreThanFactors;
    if (factors.length === 0) return polled && finished[0] && finished[1] ? comparison.sameSetup : comparison.sameSetupUnfinished;
    if (!sameSource) return comparison.differentPoints;
    if (support.delta === null) return comparison.nobodyClear(support.a.total === 0 && support.b.total === 0 ? "either side" : "one side");
    if (inDoubt(supportResponses)) return comparison.inDoubt;
    return support.clear ? comparison.clear : comparison.maybeChance;
  };
  const note = [opening()];
  if (!polled) note.push(comparison.sources(first.finalSource, second.finalSource));
  const inSupport = support.delta !== null && inDoubt(supportResponses);
  const prompts = found.decisions
    .filter(({ options, responses }) => inDoubt(responses) && options.some(({ change }) => change.delta !== null))
    .map(({ prompt }) => prompt);
  if (inSupport || prompts.length > 0) note.push(comparison.missing(inSupport, prompts));
  if (!finished[0] && !finished[1]) note.push(comparison.neitherCompleted);
  else if (!finished[0] || !finished[1]) note.push(comparison.notCompleted(finished[0] ? "second" : "first"));
  return note.join(" ");
}

/** The second run against the first. The setups of the fake have the same factors, in the same order. */
export function compareRuns(a: Compared, b: Compared): Comparison {
  const [first, second] = [a.results, b.results];
  const partial = [first, second].some(({ status, finalSource }) => status !== "completed" || finalSource === "lastRound");
  const caveatOf = (responses: ResponsesPair): ComparisonCaveat | null => (inDoubt(responses) ? "missingAnswers" : partial ? "partialRun" : null);
  const supportResponses = { a: first.support.responses, b: second.support.responses };
  const support = deltaOf(first.support.latest.support, second.support.latest.support, supportResponses);
  const decisions = first.decisions.flatMap((decision) => {
    if (decision.kind !== "choice") return [];
    const other = second.decisions.find((one) => one.kind === "choice" && one.prompt === decision.prompt);
    if (other?.kind !== "choice") return [];
    const responses = { a: decision.responses, b: other.responses };
    const options = decision.options.flatMap(({ option, latest }, at) => {
      const theirs = other.options[at].latest;
      return latest && theirs ? [{ option, change: deltaOf(latest, theirs, responses) }] : [];
    });
    return options.length === 0 ? [] : [{ prompt: decision.prompt, options, responses, caveat: caveatOf(responses) }];
  });
  const factors = a.config.factors.flatMap(({ name, value }: Factor, at) => {
    const theirs = b.config.factors[at].value;
    return value === theirs ? [] : [{ name, a: value, b: theirs }];
  });
  const found = { factors, otherDifferences: otherDifferences(a.config, b.config), support, supportResponses, decisions };
  return {
    a: a.id,
    b: b.id,
    seeds: { a: a.config.seed, b: b.config.seed },
    caveat: caveatOf(supportResponses),
    note: noteOf(first, second, found),
    ...found,
  };
}
