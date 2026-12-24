/** What was checked about a run, in a few words. */
import type { Results, Simulation, Warning } from "../../../api/types";
import { everyone, finalSourceNotes, leftOut, leftOutText, notToUse, ofTotal } from "../../../viz/format";
import { NARROW_SPREAD } from "../../../viz/limits";
import { counted, decimal, percent, whole } from "../../../ui/numbers";
import { pollOf } from "./decisions";
import type { Missing, Reading } from "./reading";

/** The core's words on a question of the final poll that too many people are missing from. `null` is the statement itself. */
export const doubtAbout = ({ reliability }: Results, outcomeId: string | null): Warning | undefined =>
  reliability.warnings.find((warning) => warning.kind === "missingAnswers" && warning.outcomeId === outcomeId);

/** The core's words on what else is missing: how people feel, or posts and answers that could not be sorted. */
export const warningsAbout = ({ reliability }: Results, kind: "missingMood" | "unsortedText", outcomeId: string | null = null): Warning | undefined =>
  reliability.warnings.find((warning) => warning.kind === kind && warning.outcomeId === outcomeId);

/** What makes the whole result one that should not be used. */
export const unusableBecause = ({ reliability }: Results): Warning[] => reliability.warnings.filter(({ unusable }) => unusable);

/** What to know about the method itself, whatever was found. */
const limitOfMethod = "Simulated people, not a forecast";
/** The same where a line has room for less. */
const limitInShort = "Not a forecast";
/** Said in place of any finding about the example, which no model wrote. */
export const sampleUnchecked = "Example data. Nothing was checked.";

const checksToCome = "The other checks follow when the run finishes";

/** What the checks found, in numbers. It is no verdict on the result: nothing here can tell whether real people would answer the same. */
export function readChecks({ sample, status }: Simulation, results: Results): Reading | Missing {
  if (sample) return { missing: sampleUnchecked };
  const { warnings, answered, planned } = results.reliability;
  const noise = results.mindsChanged?.noise;
  const running = status === "running";
  const complete = !running && answered === planned;
  const fact =
    complete && noise && noise.count > 0
      ? `${ofTotal(noise)} changed when asked twice`
      : `${answered} of ${planned} answered something${running ? " so far" : ""}`;
  const about = { note: limitOfMethod, shortNote: limitInShort };
  // Without a warning its count would be the largest thing here, and read as a promise.
  if (warnings.length === 0) {
    return { figure: whole(answered), unit: `of ${whole(planned)}`, countUnit: true, meaning: `Answered${running ? " so far" : ""}, no warnings`, ...about, tooltip: running ? checksToCome : fact };
  }
  const unusable = unusableBecause(results).length > 0;
  return {
    figure: whole(warnings.length),
    unit: warnings.length === 1 ? "warning" : "warnings",
    meaning: unusable ? notToUse : fact,
    ...(unusable ? { note: fact, shortNote: `${answered} of ${planned} answered` } : about),
    tooltip: running ? checksToCome : fact,
  };
}

export interface Check {
  name: string;
  /** The name on a widget, whose lines are too short for the whole one. */
  short?: string;
  value: string;
  why: string;
}

/** Whether nobody gave a clear answer to any question, so that there is nothing to be careful with. */
export const nobodyClear = ({ support, decisions }: Results): boolean =>
  everyone(support.responses) > 0 && support.responses.clear === 0 && decisions.every((decision) => (pollOf(decision)?.clear ?? 0) === 0);

/** Whether a warning is about a question that has answers, and not one that is clear. */
const isSilent = ({ support, decisions }: Results, { kind, outcomeId }: Warning): boolean => {
  if (kind !== "missingAnswers") return false;
  const decision = decisions.find((one) => one.outcomeId === outcomeId);
  return (outcomeId === null ? support.responses : decision && pollOf(decision))?.clear === 0;
};
export const silentQuestions = (results: Results): Warning[] => results.reliability.warnings.filter((warning) => isSilent(results, warning));

/** Where the questions are that a line only counts. */
const listedInChecks = "Checks lists them.";

/** How many questions `warnings` are about, and whether the statement is with them, which no other place calls a question. */
function subjectsOf(warnings: readonly Warning[]): { questions: number; statement: boolean } {
  const questions = warnings.filter(({ outcomeId }) => outcomeId !== null).length;
  return { questions, statement: questions < warnings.length };
}

/** The questions nobody was clear on, when there are several. */
export function silentText(silent: readonly Warning[]): string {
  const { questions, statement } = subjectsOf(silent);
  const which = `${statement ? "on the statement or " : ""}to ${counted(questions, "question", "questions")}`;
  return `Nobody gave a clear answer ${which}, so they have no results. ${listedInChecks}`;
}

/** The questions with missing answers that have no line of their own. `more` where others have one. */
export function restText(rest: readonly Warning[], more: boolean): string {
  const { questions, statement } = subjectsOf(rest);
  if (questions === 0) return `The statement has missing answers. ${listedInChecks}`;
  const which = counted(questions, `${more ? "more " : ""}question`, `${more ? "more " : ""}questions`);
  const verb = questions === 1 && !statement ? "has" : "have";
  return `${statement ? "The statement and " : ""}${which} ${verb} missing answers. ${listedInChecks}`;
}

/**
 * How many clear answers are behind each question that somebody is missing from, the one that misses most first. Counts
 * the poll that the Decisions widget shows.
 */
function clearAnswers({ support, decisions, status }: Results): Check[] {
  const questions = [
    { name: "Clear views of the statement", short: "Statement", responses: support.responses },
    ...decisions.map((decision) => ({
      name: `Clear ${decision.responses ? "" : "first "}answers to \u201c${decision.prompt}\u201d`,
      short: decision.prompt,
      responses: pollOf(decision),
    })),
  ].flatMap(({ name, short, responses }) => (responses && everyone(responses) > 0 ? [{ name, short, responses }] : []));
  const missing = questions.filter(({ responses }) => leftOut(responses) > 0);
  if (questions.length > 0 && missing.length === 0) {
    const unasked = decisions.length + 1 - questions.length;
    const why =
      unasked === 0
        ? "Every question got a clear answer from everyone who was asked."
        : `${counted(unasked, "question was", "questions were")} not asked${status === "running" ? " yet" : ""}. Everyone gave a clear answer to the others.`;
    return [{ name: "Left out of a number", short: "Left out", value: "Nobody", why }];
  }
  return missing
    .sort((a, b) => leftOut(b.responses) / everyone(b.responses) - leftOut(a.responses) / everyone(a.responses))
    .map(({ name, short, responses }) => ({ name, short, value: `${responses.clear} of ${everyone(responses)}`, why: `Left out: ${leftOutText(responses)}.` }));
}

/** What the spread of the first views says about the people, with the two ends of its scale. */
const spreadNote = (spread: number): string =>
  `0 is one shared view, 1 is two opposite halves. ${
    spread < NARROW_SPREAD
      ? `Under ${decimal(NARROW_SPREAD, 2)}, people may be too alike to disagree.`
      : `From ${decimal(NARROW_SPREAD, 2)} up, views differ enough.`
  }`;

/** How sure people said they are, which only a poll asks. */
function confidenceCheck({ reliability: { meanConfidence, confidenceResponses }, status }: Results): Check {
  const why =
    meanConfidence !== null
      ? "How sure people said they are. It does not make the result more certain."
      : confidenceResponses !== null
        ? "Nobody said how sure they are."
        : status === "running"
          ? "The final poll asks how sure people are."
          : "The run ended before the final poll asked how sure people are.";
  return { name: "Mean confidence", value: meanConfidence === null ? "None" : percent(meanConfidence), why };
}

/** What was checked about a run, the most telling first. */
export function checksOf(results: Results): Check[] {
  const { reliability, mindsChanged, finalSource } = results;
  const { answered, planned, failedCallRate, failedPollRate, repeatedPosts, unclearAnswers, copiedExamples, keptStances, baselineSpread } =
    reliability;
  const checks: Check[] = [
    { name: "Answered something", short: "Answered", value: `${answered} of ${planned}`, why: "People who were clear on at least one question. The numbers leave out the rest." },
    ...clearAnswers(results),
  ];
  if (failedPollRate !== null) {
    checks.push({ name: "Failed in the final poll", short: "Failed polls", value: percent(failedPollRate), why: "The more fail, the fewer people the final numbers stand for." });
  }
  if (mindsChanged?.noise) {
    checks.push({ name: "Answer noise", value: ofTotal(mindsChanged.noise), why: "Views that changed when people were asked twice. If many did, small changes mean little." });
  }
  checks.push(
    confidenceCheck(results),
    { name: "Repeated posts", value: percent(repeatedPosts), why: "Copies make a view look more common than it is." },
    baselineSpread === null
      ? { name: "Spread of first views", short: "First spread", value: "None", why: "Nobody gave a clear first answer." }
      : { name: "Spread of first views", short: "First spread", value: decimal(baselineSpread, 2), why: spreadNote(baselineSpread) },
    { name: "Answers not understood", short: "Not understood", value: String(unclearAnswers), why: "They count as missing. The more there are, the fewer people a number stands for." },
    { name: "Changes without a reason", short: "No reason given", value: String(keptStances), why: "The earlier view was kept. Many of them can hide real movement." },
  );
  if (copiedExamples > 0) {
    checks.push({ name: "Copies of the example", short: "Copied examples", value: String(copiedExamples), why: "The model repeated the format it was shown instead of answering." });
  }
  checks.push({ name: "Failed steps", value: percent(failedCallRate), why: "A step is one task for the model, such as an answer or a post. Each failure leaves a gap." });
  if (finalSource !== "poll") checks.push({ name: "Final poll", value: "None", why: finalSourceNotes[finalSource] ?? "" });
  return checks;
}
