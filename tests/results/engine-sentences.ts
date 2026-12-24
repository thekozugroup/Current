/**
 * Every sentence of the engine that the fake results repeat, character for character, in the one place of
 * these tests. They come from `metrics/`, `storage/ends.rs`, `engine/mod.rs` and `providers/mod.rs`
 * in `crates/current-core/src`.
 */
import type { NotCompared, NotComparedReason, Phase, Results } from "../../src/api/types";
import { percent } from "../../src/ui";

/** Shortens a text to at most `max` characters, at the end of a word where possible. */
export function clip(text: string, max: number): string {
  const characters = [...text.trim()];
  if (characters.length <= max) return characters.join("");
  const head = characters.slice(0, max - 1).join("");
  const space = head.search(/\s\S*$/);
  return `${head.slice(0, space * 2 > head.length ? space : head.length).replace(/[ ,;:.]+$/, "")}…`;
}

/** A text with one space where it has several, and none around it. */
export const oneLine = (text: string): string => text.split(/\s+/).filter(Boolean).join(" ");

/** A quoted text as the last words of a sentence, with one mark: the text's own or a full stop. */
export const quotedLast = (text: string): string => `“${text}”${/[?!.]$/.test(text) ? "" : "."}`;

export const caveat =
  "These people are simulated. Their reactions can surface arguments and weak spots worth checking. They do not forecast what real people will do, and the intervals reflect sample size only.";

/** What a run is doing. The sentences hold no counts of people, which are in the steps. */
export const progress: Partial<Record<Phase, (round: number, rounds: number) => string>> = {
  preparing: () => "Preparing the scenario",
  population: () => "Creating the people",
  baseline: () => "Collecting first answers",
  rounds: (round, rounds) => `Round ${round} of ${rounds}`,
  final: () => "Taking the final poll",
  report: () => "Writing the report",
  done: () => "Done",
};

export const serverError = "The endpoint had a server error (503). Try again in a moment.";

/** What a run says that is over while its end cannot be stored, as long as it is `running`. */
export const endNotSaved = "This run is not saved yet because the disk is full. Free some space and Current will save it.";
/** The same while another program holds the data. */
export const endHeldUp =
  "This run is not saved yet because another program is using Current’s data. Close other programs that use Current, such as an AI agent, and Current will save it.";

export const agreementNotes = {
  onePerson: "One person always agrees with themselves.",
  veryHigh: "Agreement this high can come from one model writing every answer.",
};

/** What a change of views is worth, next to those who changed when they were asked twice. */
export const mindsChanged = {
  none: "No views changed.",
  inDoubt: "Too many people gave no clear position to say whether the discussion changed views.",
  notAskedTwice: "First answers were not all asked twice, so some of this change may be chance.",
  againstNoise: (count: number, total: number, larger: boolean) =>
    `Asking the same question twice changed ${count === 0 ? "none" : count} of ${total} views. The change after the discussion ${larger ? "is larger than that" : "cannot be told apart from that"}.`,
};

const lastViews = "so these are the last views collected. Questions that only the final poll asks have no final result.";
const shares = "shares, so the real split may differ";
const mean = "mean, so the real one may differ";

const onStatement = "on whether they support the statement.";
const toQuestion = (prompt: string): string => `to ${quotedLast(clip(prompt, 80))}`;

/** Who is missing. The engine builds this part first and then says what they are left out of, so the two are compared apart. */
function who(missing: number, asked: number, late: number, question: string): string {
  if (missing === 0) return `The run ended before ${late} of ${asked + late} people gave an answer ${question}`;
  if (late === 0) return `${missing} of ${asked} people gave no clear answer ${question}`;
  return `${missing} of ${asked} people gave no clear answer ${question} The run ended before it asked ${late} more.`;
}
const leftOut = (missing: string, of: string): string => `${missing} They are left out of the ${of}.`;

export const warnings = {
  noPoll: `The run ended without a final poll, ${lastViews}`,
  smallPoll: `Too few people answered the final poll, ${lastViews}`,
  endedEarly: "The run ended early. These numbers stand only for the people who answered.",
  nobodyOnStatement: "Nobody gave a clear answer on whether they support the statement, so there is no result for it.",
  someOnStatement: (missing: number, asked: number) =>
    leftOut(who(missing, asked, 0, onStatement), shares),
  nobodyOnQuestion: (prompt: string) =>
    `Nobody gave a clear answer to this question, so it has no result: ${quotedLast(clip(prompt, 80))}`,
  /** The same two of a run that ended while it was asking. */
  someLateOnStatement: (missing: number, asked: number, late: number) =>
    leftOut(who(missing, asked, late, onStatement), shares),
  someLateOnQuestion: (missing: number, asked: number, late: number, prompt: string, scale: boolean) =>
    leftOut(who(missing, asked, late, toQuestion(prompt)), scale ? mean : shares),
  someOnQuestion: (missing: number, asked: number, prompt: string, scale: boolean) =>
    leftOut(who(missing, asked, 0, toQuestion(prompt)), scale ? mean : shares),
  copiedExample: (copied: number, replies: number) =>
    `${copied} of ${replies} answers copy the example from the prompt. Do not use this result. Try a larger model.`,
  repeatedPosts: (share: number) => `${percent(share)} of posts nearly repeat an earlier one.`,
  lowCoverage: (answered: number, planned: number) =>
    answered === 0
      ? `None of the ${planned} people gave a clear answer, so there are no final numbers.`
      : `Only ${answered} of ${planned} people are behind the final numbers. Do not use this result.`,
  nobodyFelt: (names: string) => `Nobody gave a clear answer on their ${names}, so there are no numbers for it.`,
  someFelt: (missing: number, people: number, names: string, several: boolean) =>
    `${several ? "Up to " : ""}${missing} of ${people} people gave no clear answer on their ${names}. They are left out of those numbers.`,
  unclearAnswers: (unclear: number, points: number) =>
    unclear >= points
      ? `None of the ${points} questions in the polls got a clear answer, even when asked twice, so there are no numbers for them.`
      : `${unclear} of ${points} questions in the polls got no clear answer, even when asked twice. They are left out of the numbers.`,
  failedCalls: (steps: number, poll: number, discussion: boolean) => {
    const inPoll = poll === 0 ? "" : `, and ${percent(poll)} in the ${discussion ? "final poll" : "first answers"}`;
    return `${percent(steps)} of steps got no usable reply from the model${inPoll}. A larger model or fewer requests at once may help.`;
  },
  lowSpread: "First answers were nearly the same. The model may be writing one opinion for everyone.",
  nearUnanimous: (option: string, prompt: string) =>
    `Nearly everyone answered “${clip(option, 60)}” to ${quotedLast(clip(prompt, 80))} Real groups rarely agree this much.`,
  withinNoise: "The change in views cannot be told apart from the model varying its answers.",
  missingAnalysis: (missing: string) => `The model could not produce ${missing}. The numbers are not affected.`,
  unsortedPosts: (unsorted: number, posts: number) =>
    `${unsorted} of ${posts} posts could not be sorted into themes. The shares of the themes leave them out.`,
  unsortedAnswers: (unsorted: number, answered: number, prompt: string) =>
    unsorted === answered
      ? `The answers to this question could not be sorted into groups: ${quotedLast(clip(prompt, 80))}`
      : `${unsorted} of ${answered} answers could not be sorted into groups. The shares of the groups leave them out. The question is ${quotedLast(clip(prompt, 80))}`,
};

const measured: Record<Results["finalSource"], string> = {
  poll: "its final poll",
  lastRound: "the last round of discussion",
  baseline: "the first answers",
};

/** What the note under a comparison is made of. */
export const comparison = {
  unusable: (first: boolean, second: boolean) =>
    first && second
      ? "Do not use this comparison: neither run’s result is usable."
      : first
        ? "Do not use this comparison: the first run’s result is not usable."
        : "Do not use this comparison: the second run’s result is not usable.",
  sameSetup: "The setups are the same, so any difference shows how much results vary between runs.",
  sameSetupAndSeed:
    "The setups and seeds are the same, so any difference shows how much results vary with the same mix of people. With another seed they can vary more.",
  sameSetupUnfinished:
    "The setups are the same, but these are not the final polls of two completed runs, so the difference does not show how much results vary between runs.",
  moreThanFactors: "More than the factors differ, so the factors alone do not explain the difference.",
  severalFactors: "Several factors differ. Change one at a time to see what each does.",
  differentPoints:
    "One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it.",
  nobodyClear: (where: "either side" | "one side") =>
    `One factor differs, but no one took a clear position on ${where}, so support cannot be compared.`,
  inDoubt: "One factor differs, but the difference in support cannot be called clear.",
  clear: "One factor differs, and the difference in support is larger than chance among these people would explain.",
  maybeChance: "One factor differs, and the difference in support is small enough to be chance.",
  sources: (first: Results["finalSource"], second: Results["finalSource"]) =>
    first === second
      ? `Both runs’ numbers come from ${measured[first]}.`
      : `The first run’s numbers come from ${measured[first]}, the second run’s from ${measured[second]}.`,
  /** Prompts are joined by “and” alone, because no comma may follow a quoted question. */
  missing: (support: boolean, prompts: string[]) => {
    const quoted = prompts.map((prompt) => clip(oneLine(prompt), 100));
    const answers = [...quoted.slice(0, -1).map((prompt) => `“${prompt}”`), ...quoted.slice(-1).map(quotedLast)].join(" and ");
    const places = [...(support ? [prompts.length > 0 ? "in support" : "in support."] : []), ...(answers ? [`in the answers to ${answers}`] : [])];
    return `People without a clear answer could explain the difference ${places.join(" and ")}`;
  },
  neitherCompleted: "Neither run was completed.",
  notCompleted: (which: "first" | "second") => `The ${which} run was not completed.`,
  chance: "A clear difference is beyond chance among the people in these two runs. Whole runs vary too, so run each setup again to check.",
  chanceOfMany: (differences: number) => `Of the ${differences} differences here, about 1 in 20 can look clear by chance.`,
};

/** Why a question is not compared. */
const notComparedReasons: Record<NotComparedReason, string> = {
  open: "Answers in free text are not compared",
  onlyInFirst: "Only the first run asks this question",
  onlyInSecond: "Only the second run asks this question",
  differentKind: "The two runs ask for different kinds of answers to this question",
  differentScale: "The two runs use different scales for this question",
  differentOptions: "Only one run offers some options of this question",
  noFinalPoll: "A run without a final poll has no final answers to this question",
};
export const notCompared = (prompt: string, reason: NotComparedReason): NotCompared => ({
  prompt,
  reason,
  message: `${notComparedReasons[reason]}: ${quotedLast(clip(oneLine(prompt), 100))}`,
});
