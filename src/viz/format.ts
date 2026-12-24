import type { Band, Emotion, FinalSource, Phase, Progress, Responses, Share, SimulationStatus, Stage } from "../api/types";
import { decimal, exact, inPoints, people, percent, whole } from "../ui/numbers";
import { STANCE_LIMIT } from "./limits";

/** "3", "3 and 5", "3, 5 and 7". */
export const inList = (items: readonly string[]): string =>
  items.length < 2 ? (items[0] ?? "") : `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`;

/** What each view is called on screen. */
export const bandNames: Record<Band, string> = { support: "Support", neutral: "Neutral", oppose: "Oppose" };
/** The bands as they are stacked, from the top. */
export const bandOrder: readonly Band[] = ["support", "neutral", "oppose"];

/** The band a stance is in, by the engine's limit. */
export function bandOf(stance: number): Band {
  if (stance > STANCE_LIMIT) return "support";
  return stance < -STANCE_LIMIT ? "oppose" : "neutral";
}

/** What a person thinks: one of the bands, or nothing that could be told from their answers. */
export type Position = Band | "unclear";
export const positionNames: Record<Position, string> = { ...bandNames, unclear: "No clear view" };
/** What someone's stance says. Without one they answered, and never took a clear position. */
export const positionOf = (stance: number | null): Position => (stance === null ? "unclear" : bandOf(stance));

export const ofTotal = (share: Share): string => `${share.count} of ${share.total}`;
/** A number that may be missing, for `If`, which takes a zero for nothing as well. */
export const known = (value: number | null): { value: number } | null => (value === null ? null : { value });
/** Whether a share is one of nobody, which is no share at all. */
export const isEmpty = (share: Share): boolean => share.total === 0;
/** Why a number that needs people's answers is not there. */
export const nobodyAnswered = "Nobody gave a clear answer";
/** Said in place of any number of a result that the engine says not to use. */
export const notToUse = "Do not use this result";
/** Why a number that needs people's feelings is not there. */
export const nobodyFelt = "Nobody said how they feel";
/** A share with its count and the total: "54% · 15 of 28". `empty` is what a share of nobody says. */
export const shareText = (share: Share, empty = "No clear answers"): string =>
  isEmpty(share) ? empty : `${percent(share.share)} · ${ofTotal(share)}`;
/** "95% interval 36–71%". */
export const intervalText = (share: Share): string =>
  `95% interval ${inPoints(share.low)}–${percent(share.high)}`;

/* Who is not in a share */

/** Everyone a question was for: those who were asked, and those a stopped run did not get to. */
export const everyone = ({ asked, notReached }: Responses): number => asked + notReached;
/** How many of them are in no share. */
export const leftOut = ({ unclear, noReply, notReached }: Responses): number => unclear + noReply + notReached;
/** "11 unclear, 1 no reply, 3 not asked". Only for a question that somebody is missing from. */
export const leftOutText = ({ unclear, noReply, notReached }: Responses): string =>
  [
    unclear > 0 ? `${whole(unclear)} unclear` : "",
    noReply > 0 ? `${whole(noReply)} no reply` : "",
    notReached > 0 ? `${whole(notReached)} not asked` : "",
  ].filter(Boolean).join(", ");
/** "11 of 24 left out". */
export const leftOutOf = (responses: Responses): string => `${whole(leftOut(responses))} of ${whole(everyone(responses))} left out`;
/** Who is missing, in sentences. */
export function leftOutSentence(responses: Responses): string {
  const { unclear, noReply, notReached } = responses;
  const why = [
    unclear > 0 ? `${whole(unclear)} gave no clear answer` : "",
    noReply > 0 ? `${whole(noReply)} did not reply` : "",
    notReached > 0 ? `${whole(notReached)} ${notReached === 1 ? "was" : "were"} not asked` : "",
  ].filter(Boolean);
  return `Left out: ${whole(leftOut(responses))} of ${people(everyone(responses))}. ${inList(why)}.`;
}

/** What a mean is out of. On a scale that goes below zero, "of 3" would say the wrong thing. */
export const scaleRange = ({ min, max }: { min: number; max: number }): string =>
  min < 0 ? `from ${exact(min)} to ${exact(max)}` : `of ${exact(max)}`;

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

/** Whether a run ended before it was complete. */
export const endedEarly = (status: SimulationStatus): boolean => status === "failed" || status === "cancelled";

/** What the engine is doing. */
const phaseNames: Record<Phase, string> = {
  idle: "Waiting to start",
  preparing: "Preparing the scenario",
  population: "Creating the people",
  baseline: "Collecting first answers",
  stability: "Asking everyone again",
  rounds: "Discussion",
  final: "Taking the final poll",
  themes: "Finding themes",
  report: "Writing the report",
  done: "Done",
};

/** The steps that ask every person, in the words for a place with little room. Of these the count says something. */
const pollNames: Partial<Record<Phase, string>> = { baseline: "First answers", stability: "Asking again", final: "Final poll" };

/** How far a step is, of the steps that ask every person: "9 of 28". */
const stepCount = ({ phase, stepDone, stepTotal }: Progress): string =>
  pollNames[phase] && stepTotal > 0 ? `${whole(stepDone)} of ${whole(stepTotal)}` : "";

/** What a run is doing: "Collecting first answers, 9 of 28". The engine's message counts the rounds. */
export function phaseText(progress: Progress): string {
  const words = progress.phase === "rounds" && progress.message ? progress.message : phaseNames[progress.phase];
  return [words, stepCount(progress)].filter(Boolean).join(", ");
}

/** The same in few words, parted so that a narrow place can cut the words, their comma included, and never the count. */
export function phaseParts(progress: Progress): { words: string; count: string } {
  const count = stepCount(progress);
  return count ? { words: `${pollNames[progress.phase] ?? ""},`, count } : { words: phaseText(progress), count };
}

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
  lastRound: "No final poll. The numbers are each person\u2019s last view in the discussion.",
  baseline: "No discussion. The numbers are the first answers.",
};
