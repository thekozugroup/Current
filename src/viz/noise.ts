/**
 * When a change is said to be noise. The engine tells which changes are no larger than answers that vary by themselves,
 * and a widget, its detail and the table of a space all ask here whether to say so: not of a change that reads as none.
 */
import type { Decision, Headline, Results } from "../api/types";
import { signed, inPoints } from "../ui/numbers";

/** Said of such a change, in a sentence and on its own. "Noise" is the measure's name, and no word for a reader. */
export const mayBeChance = "may be chance";
export const chanceNote = "May be chance";
/** The same of a change that is not on screen, where "May be chance" would seem to speak of the result. */
export const noClearChange = "No clear change";
/** Why, for a detail. */
export const whyChance = "People answer a little differently each time they are asked.";

const isNoise = (beyondNoise: boolean | null, isSeen: boolean): boolean => beyondNoise === false && isSeen;

/** A change of a share, which is written in whole points. */
export const isShareNoise = (change: number | null, beyondNoise: boolean | null): boolean =>
  isNoise(beyondNoise, change !== null && inPoints(change) !== 0);

/** The change in support of everyone, or of a segment. */
export const isSupportNoise = ({ supportChange, supportChangeBeyondNoise }: Pick<Headline, "supportChange" | "supportChangeBeyondNoise">): boolean =>
  isShareNoise(supportChange, supportChangeBeyondNoise);

type Scale = Extract<Decision, { kind: "scale" }>;
/** Whether the mean of a scale moved by anything that its decimals show. */
export const hasMoved = ({ change, decimals }: Pick<Scale, "change" | "decimals">): boolean =>
  change !== null && signed(change, decimals) !== signed(0, decimals);
export const isMeanNoise = (scale: Pick<Scale, "change" | "changeBeyondNoise" | "decimals">): boolean =>
  isNoise(scale.changeBeyondNoise, hasMoved(scale));

/** A change of how people feel, which is told by the score before and the score now. */
export const isMoodNoise = ({ mean, baselineMean, changeBeyondNoise }: Pick<Results["sentiment"], "mean" | "baselineMean" | "changeBeyondNoise">): boolean =>
  isNoise(changeBeyondNoise, mean !== null && baselineMean !== null && signed(mean) !== signed(baselineMean));
