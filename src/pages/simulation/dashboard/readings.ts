/** What each widget says in a few words, from the results. */
import type { Band, Decision, MindsChanged, Responses, Results, SegmentResult, Share, Simulation, Warning } from "../../../api/types";
import { bandNames, duration, emotionNames, finalSourceNotes, intervalText, isEmpty, leftOut, leftOutSentence, leftOutText, nobodyAnswered, nobodyFelt, ofTotal, pointName, scaleRange } from "../../../viz/format";
import { counted, percent, plain, signed, whole, decimal } from "../../../ui/numbers";
import type { Widget, WidgetKind } from "./layout";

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
  /** What `note` stands for when it is read aloud, where its signs would not be understood. */
  spokenNote?: string;
}

/** Why a widget has no figure, in place of one. */
export interface Missing extends Behind {
  missing: string;
}

/** A score of how people feel, which may be missing. */
export const feeling = (score: number | null): string => (score === null ? "None" : signed(score));

/** An agreement score, which may be missing. */
export const agreementText = (score: number | null): string => (score === null ? "None" : decimal(score, 2));

export const isMissing = (reading: Reading | Missing): reading is Missing => "missing" in reading;

/** The core's words on a question of the last poll that too many people are missing from. `null` is the statement itself. */
export const doubtAbout = ({ reliability }: Results, outcomeId: string | null): Warning | undefined =>
  reliability.warnings.find((warning) => warning.kind === "missingAnswers" && warning.outcomeId === outcomeId);

/** A reading with the people who are missing from it, who also have a place in what is told on hover. */
function behind<T extends Reading | Missing>(reading: T, responses: Responses | null): T {
  if (!responses || leftOut(responses) === 0) return reading;
  if (isMissing(reading)) return { ...reading, missing: `${reading.missing}: ${leftOutText(responses)}`, responses };
  const tooltip = [reading.tooltip, leftOutSentence(responses)].filter(Boolean).join(". ");
  return { ...reading, tooltip, responses };
}

/** Up to which point the numbers of an unfinished run go, or `null` for a finished one. */
export function asOf(simulation: Simulation, results: Results | null): string | null {
  const last = results?.opinion.at(-1);
  if (simulation.status === "completed" || !last) return null;
  if (last.stage === "round") return `After round ${last.round} of ${simulation.config.rounds}`;
  return last.stage === "final" ? "After the final poll" : "After the first answers";
}

const firstShown: Record<WidgetKind, string> = {
  support: "After the first answers",
  sentiment: "After the first answers",
  agreement: "After the first answers",
  tone: "After the first answers",
  segments: "After the first answers",
  decisions: "After the first answers",
  trust: "After the first answers",
  opinion: "After round 1",
  voices: "After round 1",
  posts: "After round 1",
  activity: "After round 1",
  changed: "After round 1",
  themes: "When the run finishes",
  report: "When the run finishes",
  run: "No model calls counted yet",
};

/** Why a widget is empty: when it will not be, or what kept it from having something. */
export function reasonFor(kind: WidgetKind, simulation: Simulation, results: Results | null): string {
  if (simulation.status === "running") return firstShown[kind];
  const missing = results?.reliability.warnings.find((warning) => warning.kind === "missingAnalysis");
  if (kind === "themes" && missing) return "The model returned no usable themes";
  if (kind === "report" && missing) return "The model returned no usable report";
  if (kind === "changed" && results && simulation.config.rounds > 0 && results.opinion.length > 1) return "Nobody gave two clear views";
  if (kind === "tone" && results) return nobodyFelt;
  if (kind === "posts" && results && results.engagement.rounds.length > 0) return "No replies or reactions";
  if (simulation.config.rounds === 0) return "No discussion";
  if (simulation.status === "completed") return "Nothing to count";
  const { round } = simulation.progress;
  const where = round > 0 ? `in round ${Math.min(round + 1, simulation.config.rounds)}` : "before round 1 ended";
  return `The run stopped ${where}`;
}

/** What a widget calls the first answers in a comparison, as in "+1.1 since first". */
export const inShort = "first";
const unchanged = `No change since ${inShort}`;
/** Which way a share went: "Up 14 points". */
const moved = (points: number): string => `${points > 0 ? "Up" : "Down"} ${counted(Math.abs(points), "point", "points")}`;

/** "Up 14 points since the first answers", for a detail. */
export function sinceFirst(change: number): string {
  const points = Math.round(change * 100);
  return points === 0 ? "No change since the first answers" : `${moved(points)} since the first answers`;
}
/** The same on a widget. The narrowest line has no room for the unit, which the share over it has. */
function sinceFirstOnWidget(change: number): { note: string; shortNote?: string } {
  const points = Math.round(change * 100);
  if (points === 0) return { note: unchanged };
  return { note: `${moved(points)} since ${inShort}`, shortNote: `${points > 0 ? "Up" : "Down"} ${Math.abs(points)} since ${inShort}` };
}

/** The changes of view that were made, the most common first. */
export const movesOf = ({ flows }: MindsChanged): { name: string; count: number }[] =>
  flows
    .filter(({ from, to, count }) => from !== to && count > 0)
    .sort((a, b) => b.count - a.count)
    .map(({ from, to, count }) => ({ name: `${bandNames[from]} to ${bandNames[to as Band].toLowerCase()}`, count }));

/** The segments with the most and the least support, unless there is no difference to name. */
export function widestGap(segments: readonly SegmentResult[]): { most: SegmentResult; least: SegmentResult } | null {
  const sorted = segments.filter(({ bands }) => !isEmpty(bands.support)).sort((a, b) => b.bands.support.share - a.bands.support.share);
  const [most, least] = [sorted[0], sorted.at(-1)];
  return most && least && most.bands.support.share > least.bands.support.share ? { most, least } : null;
}

/** What the figure of a leading voice is. */
export const weightedShare = "Share of responses, weighted";

/* Decisions */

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

export const meanOf = (decision: Extract<Decision, { kind: "scale" }>): number | null => decision.mean ?? decision.baselineMean;

/** What came of one outcome. */
export function readDecision(decision: Decision, running: boolean): Reading | Missing {
  return behind(figureOf(decision, running), pollOf(decision));
}

/** Why an outcome has no figure. People who were asked and gave no clear answer did answer. */
const noFigure = (decision: Decision, running: boolean): Missing => {
  if ((pollOf(decision)?.asked ?? 0) > 0) return { missing: decision.responses ? nobodyAnswered : "Nobody gave a clear first answer" };
  return { missing: running ? "When the run finishes" : "Nobody answered this in a final poll" };
};

function figureOf(decision: Decision, running: boolean): Reading | Missing {
  const first = isFirstOnly(decision) ? "First answers" : null;
  if (decision.kind === "scale") {
    const mean = meanOf(decision);
    if (mean === null) return noFigure(decision, running);
    const change = decision.change === null || Math.abs(decision.change) < 0.05 ? null : signed(decision.change, 1);
    return {
      figure: plain(mean),
      unit: scaleRange(decision),
      meaning: first ? "Mean of the first answers" : `Mean of ${decision.answered} answers`,
      note: first ? "" : change ? `${change} since ${inShort}` : unchanged,
      tooltip: decision.prompt,
    };
  }
  const [top, second] = answersOf(decision);
  if (!top || top.share.count === 0) {
    if (decision.kind === "open" && decision.answered > 0) {
      return { figure: String(decision.answered), unit: "answers", meaning: "In people\u2019s own words", note: "Not grouped", tooltip: decision.prompt };
    }
    return noFigure(decision, running);
  }
  const tied = second !== undefined && second.share.count === top.share.count;
  return {
    figure: percent(top.share.share),
    unit: ofTotal(top.share),
    countUnit: true,
    meaning: tied ? `${top.name}, tied with ${second.name}` : top.name,
    note: first ?? "",
    tooltip: `${decision.prompt} ${intervalText(top.share)}`,
  };
}

/* Trust */

/** What to know about the method itself, whatever was found. */
export const limitOfMethod = "Simulated people, not a forecast";
/** The same where a line has room for less. */
const limitInShort = "Not a forecast";
/** Said in place of any finding about the example, which no model wrote. */
export const sampleUnchecked = "Example data. Nothing was checked.";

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
      : `${answered} of ${planned} answered${running ? " so far" : ""}`;
  return {
    figure: whole(warnings.length),
    unit: warnings.length === 1 ? "warning" : "warnings",
    meaning: fact,
    note: limitOfMethod,
    shortNote: limitInShort,
    tooltip: running ? "The other checks follow when the run finishes" : fact,
  };
}

export interface Check {
  name: string;
  /** The name where a line is too short to tell one question from another. */
  short?: string;
  value: string;
  why: string;
}

/** Whether nobody gave a clear answer to any question, so that there is nothing to be careful with. */
export const nobodyClear = ({ support, decisions }: Results): boolean =>
  support.responses.asked > 0 && support.responses.clear === 0 && decisions.every((decision) => (pollOf(decision)?.clear ?? 0) === 0);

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
  ].flatMap(({ name, short, responses }) => (responses && responses.asked > 0 ? [{ name, short, responses }] : []));
  const missing = questions.filter(({ responses }) => leftOut(responses) > 0);
  if (questions.length > 0 && missing.length === 0) {
    const unasked = decisions.length + 1 - questions.length;
    const why =
      unasked === 0
        ? "Every question got a clear answer from everyone who was asked."
        : `${counted(unasked, "question was", "questions were")} not asked${status === "running" ? " yet" : ""}. Everyone gave a clear answer to the others.`;
    return [{ name: "Left out of a number", value: "Nobody", why }];
  }
  return missing
    .sort((a, b) => leftOut(b.responses) / b.responses.asked - leftOut(a.responses) / a.responses.asked)
    .map(({ name, short, responses }) => ({ name, short, value: `${responses.clear} of ${responses.asked}`, why: `Left out: ${leftOutText(responses)}.` }));
}

/** What was checked about a run, the most telling first. */
export function checksOf(results: Results): Check[] {
  const { reliability, mindsChanged, finalSource } = results;
  const { answered, planned, meanConfidence, failedCallRate, failedPollRate, repeatedPosts, unclearAnswers, copiedExamples, keptStances, baselineSpread } =
    reliability;
  const checks: Check[] = [
    { name: "Answered", value: `${answered} of ${planned}`, why: "People who gave at least one clear answer." },
    ...clearAnswers(results),
  ];
  if (failedPollRate !== null) {
    checks.push({ name: "Failed in the last poll", value: percent(failedPollRate), why: "People whose answer to the last poll failed." });
  }
  if (mindsChanged?.noise) {
    checks.push({ name: "Answer noise", value: ofTotal(mindsChanged.noise), why: "Views that changed when people were asked twice." });
  }
  checks.push(
    meanConfidence === null
      ? { name: "Mean confidence", value: "None", why: "Nobody said how sure they are." }
      : { name: "Mean confidence", value: percent(meanConfidence), why: "What people said about how sure they are." },
    { name: "Repeated posts", value: percent(repeatedPosts), why: "Copies make a view look more common than it is." },
    baselineSpread === null
      ? { name: "Spread of first views", value: "None", why: "Nobody gave a clear first answer." }
      : { name: "Spread of first views", value: decimal(baselineSpread, 2), why: "Under 0.15, people began with almost the same view." },
    { name: "Answers not understood", value: String(unclearAnswers), why: "They count as missing." },
    { name: "Changes without a reason", value: String(keptStances), why: "The earlier view was kept." },
  );
  if (copiedExamples > 0) {
    checks.push({ name: "Copies of the example", value: String(copiedExamples), why: "The model repeated the format it was shown instead of answering." });
  }
  checks.push({ name: "Failed steps", value: percent(failedCallRate), why: "Answers and other steps that failed after every retry." });
  if (finalSource !== "poll") checks.push({ name: "Final poll", value: "None", why: finalSourceNotes[finalSource] ?? "" });
  return checks;
}

/* All widgets */

const tokensOf = ({ usage }: Simulation): string => `${whole(usage.promptTokens + usage.completionTokens)} tokens`;

/** Why support has no change to tell. */
const noChange = ({ opinion }: Results): string => (opinion.length < 2 ? "The first answers" : "No clear first answers");

function read(widget: Widget, simulation: Simulation, results: Results): Reading | Missing | null {
  const now = asOf(simulation, results);
  switch (widget.kind) {
    case "support": {
      const { latest, change, responses } = results.support;
      if (isEmpty(latest.support)) return behind({ missing: nobodyAnswered }, responses);
      const reading = {
        figure: percent(latest.support.share),
        meaning: ofTotal(latest.support),
        ...(now !== null ? { note: now } : change === null ? { note: noChange(results) } : sinceFirstOnWidget(change)),
        tooltip: intervalText(latest.support),
      };
      return behind(reading, responses);
    }
    case "sentiment": {
      const { mean, baselineMean, label } = results.sentiment;
      if (mean === null) return { missing: nobodyFelt };
      const scale = "On a scale from \u22121 to +1";
      const reading = { figure: signed(mean), meaning: label ?? "" };
      // Without the first answers to compare with, the note has no place for the scale.
      if (now !== null || results.opinion.length < 2) return { ...reading, note: now ?? "The first answers", tooltip: scale };
      const first = baselineMean === null ? "unknown" : signed(baselineMean);
      return { ...reading, note: `\u22121 to +1, ${first} at ${inShort}`, spokenNote: `${scale.toLowerCase()}, ${first} in the first answers` };
    }
    case "agreement": {
      const { score, label } = results.consensus;
      if (score === null) return { missing: nobodyAnswered };
      return { figure: decimal(score, 2), meaning: label, note: now ?? "1 means one shared view", tooltip: "On a scale from 0 to 1" };
    }
    case "changed": {
      if (!results.mindsChanged) return null;
      const { changed, noise } = results.mindsChanged;
      if (isEmpty(changed)) return { missing: nobodyAnswered };
      return {
        figure: String(changed.count),
        unit: `of ${changed.total}`,
        meaning: `${percent(changed.share)} of people`,
        note: now ?? (noise ? `${noise.count} changed with no discussion` : "Since the first answers"),
        tooltip: intervalText(changed),
      };
    }
    case "opinion": {
      const last = results.opinion.at(-1);
      if (!last || (results.opinion.length < 2 && simulation.status === "running")) return null;
      const { support } = last.bands;
      if (isEmpty(support)) return { missing: nobodyAnswered };
      return { figure: percent(support.share), meaning: `support, ${ofTotal(support)}`, note: now ?? pointName(last) };
    }
    case "decisions": {
      const decision = results.decisions[widget.outcome ?? 0];
      const reading = decision ? readDecision(decision, simulation.status === "running") : null;
      return reading && !isMissing(reading) ? reading : null;
    }
    case "themes": {
      const [top] = results.themes.items;
      if (!top) return null;
      return { figure: percent(top.authors.share), meaning: top.title, note: `${ofTotal(top.authors)} who posted`, tooltip: top.summary };
    }
    case "tone": {
      const top = tonesOf(results)[0];
      if (!top) return null;
      return { figure: percent(top.share.share), meaning: emotionNames[top.emotion], note: now ?? `${ofTotal(top.share)} people`, tooltip: intervalText(top.share) };
    }
    case "segments": {
      if (results.segments.length < 2) return null;
      if (isEmpty(results.support.latest.support)) return { missing: nobodyAnswered };
      const gap = widestGap(results.segments);
      if (!gap) return { figure: "0", unit: "points", meaning: "Same support in every segment", note: now ?? "" };
      const { most, least } = gap;
      const counts = most.countsOnly || least.countsOnly;
      const points = Math.round((most.bands.support.share - least.bands.support.share) * 100);
      return {
        // Too few people for a percentage, so the counts stand for themselves.
        figure: counts ? String(most.bands.support.count) : String(points),
        unit: counts ? `of ${most.bands.support.total}` : points === 1 ? "point" : "points",
        meaning: counts ? `${most.name} support it most` : `${most.name} over ${least.name}`,
        note: counts ? `Least: ${ofTotal(least.bands.support)}` : `${percent(most.bands.support.share)} and ${percent(least.bands.support.share)} support`,
        tooltip: `Most support: ${most.name}. Least: ${least.name}.`,
      };
    }
    case "voices": {
      const [top] = results.voices.top;
      if (!top) return null;
      return {
        figure: percent(top.share),
        meaning: top.name,
        note: now ?? weightedShare,
        tooltip: `${counted(top.replies, "reply", "replies")}, ${counted(top.agrees, "agreement", "agreements")}, ${counted(top.disagrees, "disagreement", "disagreements")}`,
      };
    }
    case "activity": {
      const { rounds } = results.engagement;
      if (rounds.length === 0) return null;
      const posts = rounds.reduce((sum, round) => sum + round.posts, 0);
      const replies = rounds.reduce((sum, round) => sum + round.replies, 0);
      return {
        figure: whole(posts),
        unit: posts === 1 ? "post" : "posts",
        meaning: `${plain(posts / rounds.length)} per round`,
        note: now ?? `and ${counted(replies, "reply", "replies")}`,
        tooltip: "First answers are not counted",
      };
    }
    case "trust": {
      return readChecks(simulation, results);
    }
    case "posts":
    case "report":
    case "run":
      return null;
  }
}

const moodNames = { positive: "Positive", neutral: "Neutral", negative: "Negative" } as const;
const moods = ["positive", "neutral", "negative"] as const;

/** How many people feel positive, neutral and negative now, and felt so in the first answers. */
export const moodsOf = ({ sentiment }: Results): { name: string; latest: Share; first: Share | null }[] =>
  moods.flatMap((mood) => {
    const latest = sentiment[mood];
    return latest ? [{ name: moodNames[mood], latest, first: sentiment.baseline?.[mood] ?? null }] : [];
  });

/** The emotions people reported, the most common first. */
export const tonesOf = ({ sentiment }: Results) =>
  sentiment.emotions.filter(({ share }) => share.count > 0).sort((a, b) => b.share.count - a.share.count);

/** What an example has in place of a model. */
export const sampleModel = "Example data, no model used";
/** Why there is nothing about segments or outcomes: the setup had none. */
export const noSegments = "No segments in this simulation";
export const noOutcomes = "No outcomes in this simulation";

/** The figure of a widget, or why there is none. */
export function readingOf(widget: Widget, simulation: Simulation, results: Results | null): Reading | Missing {
  if (widget.kind === "run") {
    if (simulation.sample) return { missing: sampleModel };
    const { calls, durationMs } = simulation.usage;
    if (calls === 0) return { missing: reasonFor("run", simulation, results) };
    return { figure: whole(calls), unit: calls === 1 ? "call" : "calls", meaning: tokensOf(simulation), note: duration(durationMs) };
  }
  if (widget.kind === "segments" && results && results.segments.length < 2) {
    return { missing: noSegments };
  }
  if (widget.kind === "decisions" && results) {
    const decision = results.decisions[widget.outcome ?? 0];
    if (!decision) return { missing: noOutcomes };
    return readDecision(decision, simulation.status === "running");
  }
  return (results && read(widget, simulation, results)) ?? { missing: reasonFor(widget.kind, simulation, results) };
}

/** Whether a widget has nothing to say about this simulation and never will, so that one sentence in a small one is enough. */
export function isSpare(widget: Widget, simulation: Simulation, results: Results): boolean {
  if (simulation.status === "running") return false;
  if (widget.kind === "report") return results.report === null;
  if (widget.kind === "posts") return results.notablePosts.length === 0;
  if (widget.kind === "decisions" && widget.outcome === null) return results.decisions.length === 0;
  return isMissing(readingOf(widget, simulation, results));
}

const ordinals = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"];

/** What a Decisions widget says in a simulation that has no such outcome. */
export const noOutcome = (outcome: number): string => `This simulation has no ${ordinals[outcome]} outcome`;

/** A widget's figure in words, for screen readers. */
export function spoken(reading: Reading | Missing): string {
  if (isMissing(reading)) return reading.missing;
  const { figure, unit, meaning, note, spokenNote, responses } = reading;
  const missing = responses ? `${responses.inDoubt ? "Be careful. " : ""}${leftOutSentence(responses)}` : "";
  return [`${figure}${unit ? ` ${unit}` : ""}`, meaning, spokenNote ?? note, missing].filter(Boolean).join(", ");
}

