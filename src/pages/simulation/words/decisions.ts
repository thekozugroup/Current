/** What came of the outcomes, in a few words. */
import type { Decision, Responses, Share } from "../../../api/types";
import { intervalText, nobodyAnswered, ofTotal, scaleRange } from "../../../viz/format";
import { exact, percent, signed } from "../../../ui/numbers";
import { hasMoved, isMeanNoise, mayBeChance, noClearChange } from "../../../viz/noise";
import { behind, type Missing, type Reading, sinceFirstAnswers } from "./reading";

/** Why there is nothing about outcomes: the setup had none. */
export const noOutcomes = "No outcomes in this simulation";

type OfKind<K extends Decision["kind"]> = Extract<Decision, { kind: K }>;
export type Scale = OfKind<"scale">;
/** A decision as one of `kind`, or `null` when it is of another. */
export const ofKind = <K extends Decision["kind"]>(decision: Decision, kind: K): OfKind<K> | null =>
  decision.kind === kind ? (decision as OfKind<K>) : null;

export interface AnswerShare {
  name: string;
  share: Share;
  change: number | null;
}

/** An outcome's answers, the most common first: options as chosen, or the groups of open answers. */
export function answersOf(decision: Decision): AnswerShare[] {
  if (decision.kind === "scale") return [];
  const answers =
    decision.kind === "choice"
      ? decision.options.map(({ option, latest, baseline, change }) => ({ name: option, share: latest ?? baseline, change }))
      : decision.groups.map(({ label, share }) => ({ name: label, share, change: null }));
  return answers.sort((a, b) => b.share.count - a.share.count);
}

/** Who was behind the poll a decision shows: the last one, or the first answers when no other poll asked it. */
export const pollOf = ({ responses, baselineResponses }: Decision): Responses | null => responses ?? baselineResponses;

/** Whether a decision shows its first answers because no later poll asked it. */
export const isFirstOnly = (decision: Decision): boolean =>
  decision.kind === "choice"
    ? decision.options.every(({ latest }) => latest === null)
    : decision.kind === "scale" && decision.responses === null && decision.mean === null && decision.baselineMean !== null;

export const meanOf = (decision: Scale): number | null => decision.mean ?? decision.baselineMean;

/**
 * How far a scale's mean is from that of the first answers: "+1.1 since the first answers". Where that may be
 * chance, a detail adds it, and a widget, which has no room for both, says that instead: `tight` in the fewest words.
 * Empty where there is nothing to compare.
 */
export function sinceFirstMean(scale: Scale, form: "tight" | "short" | "full" = "short"): string {
  const { change, decimals } = scale;
  const since = form === "tight" ? "since first answers" : sinceFirstAnswers;
  if (change === null) return "";
  if (!hasMoved(scale)) return `No change ${since}`;
  const moved = signed(change, decimals);
  if (!isMeanNoise(scale)) return `${moved} ${since}`;
  return form === "full" ? `${moved} ${since}, ${mayBeChance}` : `${moved}, ${mayBeChance}`;
}

/** Who the most common answer shares its place with: ", tied with Take the bus", ", tied with 2 others". */
function tiedText([top, ...others]: readonly AnswerShare[]): string {
  const tied = others.filter(({ share }) => share.count === top.share.count);
  if (tied.length === 0) return "";
  return `, tied with ${tied.length === 1 ? tied[0].name : `${tied.length} others`}`;
}

/** What came of one outcome. */
export function readDecision(decision: Decision, running: boolean): Reading | Missing {
  return behind(figureOf(decision, running), pollOf(decision));
}

/** Said under a question, where “When the run finishes” would read as an answer to it. */
const resultsToCome = "Results come when the run finishes";

/** Why an outcome has no figure. People who were asked and gave no clear answer did answer. */
const noFigure = (decision: Decision, running: boolean): Missing => {
  if ((pollOf(decision)?.asked ?? 0) > 0) return { missing: decision.responses ? nobodyAnswered : "Nobody gave a clear first answer" };
  return { missing: running ? resultsToCome : "Nobody answered this in the final poll" };
};

function figureOf(decision: Decision, running: boolean): Reading | Missing {
  const firstOnly = isFirstOnly(decision);
  if (decision.kind === "scale") {
    const mean = meanOf(decision);
    if (mean === null) return noFigure(decision, running);
    return {
      figure: exact(mean),
      unit: scaleRange(decision),
      meaning: firstOnly ? "Mean of the first answers" : `Mean of ${decision.answered} answers`,
      note: sinceFirstMean(decision),
      shortNote: isMeanNoise(decision) ? noClearChange : decision.baselineMean === null || decision.change === null ? undefined : `First answers: ${exact(decision.baselineMean)}`,
      tooltip: decision.prompt,
    };
  }
  const answers = answersOf(decision);
  const [top] = answers;
  if (!top || top.share.count === 0) {
    if (decision.kind === "open" && decision.answered > 0) {
      return { figure: String(decision.answered), unit: "answers", meaning: "In people\u2019s own words", note: "Not grouped", tooltip: decision.prompt };
    }
    return noFigure(decision, running);
  }
  return {
    figure: percent(top.share.share),
    unit: ofTotal(top.share),
    countUnit: true,
    meaning: `${top.name}${tiedText(answers)}`,
    note: firstOnly ? "First answers" : "",
    firstOnly,
    tooltip: `${decision.prompt} ${intervalText(top.share)}`,
  };
}
