import { locale } from "nsh";
import type { Band, Emotion, FinalSource, Phase, Responses, Share, Stage } from "../api/types";

const minus = "\u2212";

/** What each view is called on screen. */
export const bandNames: Record<Band, string> = { support: "Support", neutral: "Neutral", oppose: "Oppose" };
/** The bands as they are stacked, from the top. */
export const bandOrder: readonly Band[] = ["support", "neutral", "oppose"];

/** The band a stance is in. The limits are the engine's: above +0.2 is support, below -0.2 is oppose. */
export function bandOf(stance: number): Band {
  if (stance > 0.2) return "support";
  return stance < -0.2 ? "oppose" : "neutral";
}

/** What a person thinks: one of the bands, or nothing that could be told from their answers. */
export type Position = Band | "unclear";
export const positionNames: Record<Position, string> = { ...bandNames, unclear: "No clear view" };
/** What someone's stance says. Without one they answered, and never took a clear position. */
export const positionOf = (stance: number | null): Position => (stance === null ? "unclear" : bandOf(stance));

/** A whole number as the system writes it: "1,234". */
export const whole = (value: number): string => new Intl.NumberFormat(locale()).format(value);

/** A number with as many decimals as asked for, as the system writes it: "0.53". */
export const decimal = (value: number, digits: number): string =>
  new Intl.NumberFormat(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value);

/** "1 person", "3 people". */
export const counted = (count: number, one: string, many: string): string =>
  `${whole(count)} ${count === 1 ? one : many}`;
export const people = (count: number): string => counted(count, "person", "people");

export const percent = (share: number): string => `${Math.round(share * 100)}%`;
export const ofTotal = (share: Share): string => `${share.count} of ${share.total}`;
/** Whether a share is one of nobody, which is no share at all. */
export const isEmpty = (share: Share): boolean => share.total === 0;
/** Why a number that needs people's answers is not there. */
export const nobodyAnswered = "Nobody gave a clear answer";
/** Why a number that needs people's feelings is not there. */
export const nobodyFelt = "Nobody said how they feel";
/** "54% · 15 of 28". */
export const shareText = (share: Share): string =>
  isEmpty(share) ? "No answers" : `${percent(share.share)} · ${ofTotal(share)}`;
/** "95% interval 36–71%". */
export const intervalText = (share: Share): string =>
  `95% interval ${Math.round(share.low * 100)}–${Math.round(share.high * 100)}%`;

/* Who is not in a share */

/** How many of the people asked are in no share. */
export const leftOut = ({ unclear, noReply }: Responses): number => unclear + noReply;
/** "11 unclear, 1 no reply". Only for a question that somebody is missing from. */
export const leftOutText = ({ unclear, noReply }: Responses): string =>
  [unclear > 0 ? `${whole(unclear)} unclear` : "", noReply > 0 ? `${whole(noReply)} no reply` : ""].filter(Boolean).join(", ");
/** The same in a sentence of its own. */
export function leftOutSentence(responses: Responses): string {
  const { asked, unclear, noReply } = responses;
  const why = [
    unclear > 0 ? `${whole(unclear)} gave no clear answer` : "",
    noReply > 0 ? `${whole(noReply)} did not reply` : "",
  ].filter(Boolean).join(" and ");
  return `Not counted: ${whole(leftOut(responses))} of the ${people(asked)} asked. ${why}.`;
}

const withSign = (value: number, text: string): string => (value === 0 ? text : `${value > 0 ? "+" : minus}${text}`);

/** A score with its sign and two decimals: "+0.12". */
export function signed(score: number, digits = 2): string {
  const rounded = Number(score.toFixed(digits));
  return withSign(rounded, decimal(Math.abs(rounded), digits));
}

/** A difference between two shares in whole points: "+12", "−9", "0". */
export function signedPoints(delta: number): string {
  const points = Math.round(delta * 100);
  return withSign(points, String(Math.abs(points)));
}

/** A change in share, in words: "+18 points", "No change". */
export function changeText(delta: number): string {
  const points = Math.round(delta * 100);
  if (points === 0) return "No change";
  return `${signedPoints(delta)} ${Math.abs(points) === 1 ? "point" : "points"}`;
}

/** A plain number of a scale: "6.8", "7". */
export const plain = (value: number): string => new Intl.NumberFormat(locale(), { maximumFractionDigits: 1 }).format(value).replace(/^-/, minus);

/** What a mean is out of. On a scale that goes below zero, "of 3" would say the wrong thing. */
export const scaleRange = ({ min, max }: { min: number; max: number }): string =>
  min < 0 ? `from ${plain(min)} to ${plain(max)}` : `of ${plain(max)}`;

/** "3 min 20 s", "0.9 s". */
export function duration(ms: number): string {
  if (ms < 1_000) return `${decimal(ms / 1_000, 1)} s`;
  const seconds = Math.round(ms / 1_000);
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return seconds % 60 === 0 ? `${minutes} min` : `${minutes} min ${seconds % 60} s`;
  return minutes % 60 === 0 ? `${Math.floor(minutes / 60)} h` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "12 Dec", with the year when it is not this one. */
export function dayText(iso: string, now: Date = new Date()): string {
  const date = new Date(iso);
  const day = `${date.getDate()} ${months[date.getMonth()]}`;
  return date.getFullYear() === now.getFullYear() ? day : `${day} ${date.getFullYear()}`;
}

/** What a point of the run is called. The engine's own labels are for its exports. */
export function pointName(point: { stage: Stage; round: number }): string {
  switch (point.stage) {
    case "baseline":
      return "First answers";
    case "stability":
      return "Asked again";
    case "round":
      return `Round ${point.round}`;
    case "final":
      return "Final poll";
  }
}

/** When something was written: posts of round 0 are the first answers. */
export const roundName = (round: number): string => (round === 0 ? "first answers" : `round ${round}`);

/** What the engine is doing, while it reports no message of its own. */
export const phaseNames: Record<Phase, string> = {
  idle: "Waiting to start",
  preparing: "Preparing the scenario",
  population: "Creating the people",
  baseline: "Collecting first answers",
  stability: "Asking again to check stability",
  rounds: "Discussion",
  final: "Taking the final poll",
  themes: "Finding themes",
  report: "Writing the report",
  done: "Done",
};

export const emotionNames: Record<Emotion, string> = {
  enthusiastic: "Enthusiastic",
  hopeful: "Hopeful",
  curious: "Curious",
  neutral: "Neutral",
  skeptical: "Skeptical",
  anxious: "Anxious",
  frustrated: "Frustrated",
  angry: "Angry",
};

/** Which answers the final numbers use, when it is not the final poll. */
export const finalSourceNotes: Record<FinalSource, string | null> = {
  poll: null,
  lastRound: "There is no final poll. The final numbers use the last view each person gave during the discussion.",
  baseline: "There was no discussion. The final numbers are the first answers.",
};
