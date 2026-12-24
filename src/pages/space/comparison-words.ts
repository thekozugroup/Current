/** What a comparison says in words. `Compare.tsx` draws it. */
import type { Comparison, ComparisonCaveat, FactorDifference, NotCompared, NotComparedReason, Responses, ResponsesPair, ScaleDelta, ShareDelta } from "../../api/types";
import { changeText, counted, decimal, inPoints, signed, whole } from "../../ui";
import { inList, leftOutOf, leftOutText, shareText } from "../../viz/format";
import { hasLeftOut } from "../../viz/LeftOut";
import { mayBeChance } from "../../viz/noise";

/** The names of the two simulations. */
export interface Names {
  from: string;
  to: string;
}

const quoted = (name: string): string => `“${name}”`;
const noneClear = "None clear";
const nothing = "No difference";
export const noDifference = "No clear answers to compare";

/** How far the second side is from the first, and how sure that is. */
export interface Difference {
  /** "+12 points", "−0.4". */
  change: string;
  /** "−3 to +27". */
  interval: string;
  clear: boolean;
  /** Where none was found: how large one could still be, "up to 24 points". */
  hidden: string | null;
}

/** How many more decimals a number gets at most so that it does not read as 0. The engine sends no more. */
const FINER = 2;

/**
 * A number of a difference with its sign. One that is `clear` is not 0, so where it would read as 0 it gets another
 * decimal: "+0.3 to +24, more than chance". `null` for what is still 0 then, or is 0 and not clear.
 */
function unlessZero(value: number, decimals: number, clear: boolean): string | null {
  for (let digits = decimals; digits <= decimals + (clear ? FINER : 0); digits++) {
    const text = signed(value, digits);
    if (text !== signed(0, digits)) return text;
  }
  return null;
}

/** Both ends of an interval. A clear one leaves out 0, so an end that no decimal tells from it is said in words. */
function intervalOf(low: number, high: number, decimals: number, clear: boolean): string {
  const zero = signed(0, decimals);
  const from = unlessZero(low, decimals, clear) ?? (clear ? "above 0" : zero);
  return `${from} to ${unlessZero(high, decimals, clear) ?? (clear ? "below 0" : zero)}`;
}

/** The end of an interval that is further from 0, without its sign, where the difference itself reads as none. */
function hiddenBy(change: string, clear: boolean, low: number, high: number, amount: (size: number) => string): string | null {
  return change === nothing && !clear ? amount(Math.max(Math.abs(low), Math.abs(high))) : null;
}

const pointsUpTo = (size: number): string => {
  const points = inPoints(size);
  return points === 0 ? "less than 1 point" : `up to ${counted(points, "point", "points")}`;
};

/** Null when nobody is behind one of the sides. */
export function shareDifference({ delta, low, high, clear }: ShareDelta): Difference | null {
  if (delta === null || low === null || high === null) return null;
  const small = unlessZero(delta * 100, 0, clear);
  const change = inPoints(delta) !== 0 ? changeText(delta) : small ? `${small} points` : nothing;
  return { change, interval: intervalOf(low * 100, high * 100, 0, clear), clear, hidden: hiddenBy(change, clear, low, high, pointsUpTo) };
}

export function scaleDifference({ delta, low, high, clear, decimals }: ScaleDelta): Difference | null {
  if (delta === null || low === null || high === null) return null;
  const change = unlessZero(delta, decimals, clear) ?? nothing;
  const hidden = hiddenBy(change, clear, low, high, (size) => `up to ${decimal(size, decimals)}`);
  return { change, interval: intervalOf(low, high, decimals, clear), clear, hidden };
}

/** An option's share on one side: "54% · 13 of 24". */
export const sideText = (share: ShareDelta["a"]): string => shareText(share, noneClear);

/** A mean on one side, with the people behind it: "6.7 · 24 of 28". */
export function meanText(mean: number | null, responses: Responses | null, decimals: number): string {
  if (mean === null) return noneClear;
  const text = `${mean < 0 ? "−" : ""}${decimal(Math.abs(mean), decimals)}`;
  return responses ? `${text} · ${whole(responses.clear)} of ${whole(responses.asked)}` : text;
}

const sidesOf = ({ a, b }: ResponsesPair): Responses[] => [a, b].filter(hasLeftOut);
/** Whether so many are missing on a side that they could change what it says. */
export const isInDoubt = (responses: ResponsesPair): boolean => sidesOf(responses).some(({ inDoubt }) => inDoubt);

/** Why a difference cannot be taken as it is. */
export const caveats: Record<ComparisonCaveat, string> = {
  missingAnswers: "Too many answers are missing to call this a clear difference",
  partialRun: "At least one of the runs did not finish",
};

/** Those behind the two sides of a difference: "28 people in each", "28 and 24 clear answers". */
function behind({ a, b }: Pick<ShareDelta, "a" | "b">, onlyClear: boolean): string {
  const [one, many] = onlyClear ? ["clear answer", "clear answers"] : ["person", "people"];
  return a.total === b.total ? `${counted(a.total, one, many)} in each` : `${whole(a.total)} and ${counted(b.total, one, many)}`;
}

/**
 * Whether chance could have made the difference in support, or how large one may not show with so few people where there
 * is none, and what else speaks against taking it as it is. The interval only knows the people of the two runs, and of
 * these the clear answers, which is said when some are missing.
 */
export function verdict(
  sides: Pick<ShareDelta, "a" | "b">,
  { clear, hidden }: Pick<Difference, "clear" | "hidden">,
  responses: ResponsesPair,
  caveat: ComparisonCaveat | null,
): string {
  if (caveat === "missingAnswers") return caveats.missingAnswers;
  const onlyClear = sidesOf(responses).length > 0;
  const found = clear ? "Larger than chance among these people would explain" : `The difference ${mayBeChance}`;
  const counting = hidden
    ? `With ${behind(sides, onlyClear)}, a difference of ${hidden} may not show`
    : `${found}${onlyClear ? ", counting clear answers only" : ""}`;
  return caveat === null ? counting : `${counting}. ${caveats[caveat]}`;
}

/**
 * The line under a difference in a table. With too many answers missing, the line over the table says so. Where there is
 * no difference, there is nothing that chance could have made.
 */
export function differenceNote({ interval, clear, hidden }: Difference, caveat: ComparisonCaveat | null): string {
  if (caveat === "missingAnswers" || hidden) return interval;
  return `${interval}, ${clear ? "more than chance" : mayBeChance}`;
}

/**
 * Whether the engine's note says more than the line under the difference. With one thing changed between two whole
 * runs that everyone answered, it does not.
 */
export function needsNote({ factors, otherDifferences, caveat, unusable, supportResponses, decisions, scales }: Comparison): boolean {
  const missing = [supportResponses, ...[...decisions, ...scales].map(({ responses }) => responses)].some((pair) => sidesOf(pair).length > 0);
  return factors.length !== 1 || otherDifferences.length > 0 || caveat !== null || unusable.a || unusable.b || missing;
}
/** What the engine says on how to read it: all of it where that is needed, or else what "more than chance" leaves open. */
export const readingNote = (comparison: Comparison): string | null =>
  // The note ends with the same words on chance.
  needsNote(comparison) ? comparison.note : comparison.chanceNote;

export const factorLine = ({ name, a, b }: FactorDifference): string => `${name}: ${a ?? "not set"} → ${b ?? "not set"}`;

/** Who is missing on each side, or that a run has no such counts. Empty when nobody is. */
export function missingText({ a, b }: ResponsesPair, { from, to }: Names): string {
  const side = (responses: Responses | null, name: string) =>
    hasLeftOut(responses) ? [`${leftOutOf(responses)} in ${quoted(name)} (${leftOutText(responses)})`] : [];
  const missing = [...side(a, from), ...side(b, to)];
  const uncounted = [...(a === null ? [from] : []), ...(b === null ? [to] : [])].map(quoted);
  return [
    missing.length > 0 ? `${missing.join(", ")}.` : "",
    uncounted.length > 0 ? `Missing answers were not recorded in ${inList(uncounted)}.` : "",
  ].filter(Boolean).join(" ");
}

/** That a comparison must not be used, and because of which side. Null when both sides can be. */
export function unusableText({ a, b }: Comparison["unusable"], { from, to }: Names): string | null {
  if (!a && !b) return null;
  return `Do not use this comparison. ${a && b ? "Neither result is usable." : `The result of ${quoted(a ? from : to)} is not usable.`}`;
}

const reasons: Record<NotComparedReason, (names: Names) => string> = {
  open: () => "Answers in free text are not compared",
  onlyInFirst: ({ from }) => `Only ${quoted(from)} asks this`,
  onlyInSecond: ({ to }) => `Only ${quoted(to)} asks this`,
  differentKind: () => "The two ask for different kinds of answers",
  differentScale: () => "The two use different scales",
  differentOptions: () => "Some options are in only one of the two",
  noFinalPoll: () => "One of the two has no final answers to this",
};
/** Why a question is not compared. */
export const leftOutReason = ({ reason }: NotCompared, names: Names): string => reasons[reason](names);
