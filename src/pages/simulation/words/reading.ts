/** What every place that tells a result in a few words has in common. */
import type { OpinionPoint, Responses } from "../../../api/types";
import { inList, leftOut, leftOutSentence, leftOutText, pointName } from "../../../viz/format";
import { counted, decimal, signed } from "../../../ui/numbers";

/** Who is not in a widget's figure. `inDoubt` tells whether they could change what it says. */
interface Behind {
  responses?: Responses | null;
}

/** A widget's figure and the words around it. */
export interface Reading extends Behind {
  figure: string;
  /** A word beside the figure. */
  unit?: string;
  /** Set when `unit` is a count, which can stand under the figure as well. */
  countUnit?: boolean;
  /** What the figure means. */
  meaning: string;
  /** What stands behind it, or how it changed. */
  note: string;
  /** The same in fewer words, for where `note` has one line that is too short for it. */
  shortNote?: string;
  /** What is told when the pointer rests on it. */
  tooltip?: string;
  /** Set when no later poll asked the question, so these are its first answers. */
  firstOnly?: boolean;
  /** What `note` stands for when it is read aloud, where its signs would not be understood. */
  spokenNote?: string;
}

/** Why a widget has no figure, in place of one. */
export interface Missing extends Behind {
  missing: string;
}

/** A score of how people feel, which may be missing. */
export const feeling = (score: number | null): string => (score === null ? "None" : signed(score));

/** Sentiment at each point of the run, for screen readers. */
export const sentimentSummary = (points: readonly OpinionPoint[]): string =>
  `Sentiment. ${points.map((point) => `${pointName(point)}: ${feeling(point.meanSentiment)}`).join(", ")}`;

/** An agreement score, which may be missing. */
export const agreementText = (score: number | null): string => (score === null ? "None" : decimal(score, 2));

export const isMissing = (reading: Reading | Missing): reading is Missing => "missing" in reading;

/** A reading with the people who are missing from it, who also have a place in what is told on hover. */
export function behind<T extends Reading | Missing>(reading: T, responses: Responses | null): T {
  if (!responses || leftOut(responses) === 0) return reading;
  if (isMissing(reading)) return { ...reading, missing: `${reading.missing}: ${leftOutText(responses)}`, responses };
  const tooltip = [reading.tooltip, leftOutSentence(responses)].filter(Boolean).join(". ");
  return { ...reading, tooltip, responses };
}

/** The people missing from the views that a score is worked out from, only where they could change it. */
export const ifInDoubt = (responses: Responses): Responses | null => (responses.inDoubt ? responses : null);

/** Which changes of a list may be noise, in one sentence. Empty where none is. */
export function noiseText(changes: readonly { name: string; change: number | null; beyondNoise: boolean | null }[]): string {
  const changed = changes.filter(({ change }) => change !== null && Math.round(change * 100) !== 0);
  const noisy = changed.filter(({ beyondNoise }) => beyondNoise === false);
  if (noisy.length === 0) return "";
  if (noisy.length < changed.length) return `May be noise: ${inList(noisy.map(({ name }) => name))}.`;
  return noisy.length === 1 ? "The change may be noise." : "The changes may be noise.";
}

/** What a widget calls the first answers in a comparison, as in "+1.1 since first". */
export const inShort = "first";
export const unchanged = `No change since ${inShort}`;
/** Which way a share went: "Up 14 points". */
const moved = (points: number): string => `${points > 0 ? "Up" : "Down"} ${counted(Math.abs(points), "point", "points")}`;

/** Said beside a change that is no larger than answers that vary on their own. */
export const mayBeNoise = "may be noise";
/** "Up 14 points since the first answers", for a detail, and whether that is more than noise. */
export function sinceFirst(change: number, beyondNoise: boolean | null): string {
  const points = Math.round(change * 100);
  if (points === 0) return "No change since the first answers.";
  return `${moved(points)} since the first answers.${beyondNoise === false ? " This may be noise." : ""}`;
}
/** The same on a widget. The narrowest line has no room for the unit, which the share over it has. */
export function sinceFirstOnWidget(change: number, beyondNoise: boolean | null): { note: string; shortNote?: string } {
  const points = Math.round(change * 100);
  if (points === 0) return { note: unchanged };
  if (beyondNoise === false) {
    return { note: `${moved(points)}, ${mayBeNoise}`, shortNote: `${points > 0 ? "Up" : "Down"} ${Math.abs(points)}, ${mayBeNoise}` };
  }
  return { note: `${moved(points)} since ${inShort}`, shortNote: `${points > 0 ? "Up" : "Down"} ${Math.abs(points)} since ${inShort}` };
}

/** A widget's figure in words, for screen readers. */
export function spoken(reading: Reading | Missing): string {
  if (isMissing(reading)) return reading.missing;
  const { figure, unit, meaning, note, spokenNote, responses } = reading;
  const missing = responses ? `${responses.inDoubt ? "Be careful. " : ""}${leftOutSentence(responses)}` : "";
  return [`${figure}${unit ? ` ${unit}` : ""}`, meaning, spokenNote ?? note, missing].filter(Boolean).join(", ");
}
