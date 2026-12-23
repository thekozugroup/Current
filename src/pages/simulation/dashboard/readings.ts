/** What each widget says in a few words, from the results. */
import type { Band, Decision, MindsChanged, Results, SegmentResult, Share, Simulation, WarningKind } from "../../../api/types";
import {
  bandNames, counted, duration, emotionNames, finalSourceNotes, intervalText, isEmpty, nobodyAnswered, nobodyFelt, ofTotal, percent,
  plain, pointName, scaleRange, signed,
  whole, decimal,
} from "../../../viz/format";
import type { Widget, WidgetKind } from "./layout";

/** A widget's figure and the words around it. */
export interface Reading {
  figure: string;
  /** A word beside the figure. */
  unit?: string;
  /** What the figure means. */
  meaning: string;
  /** What stands behind it, or how it changed. */
  note: string;
  /** What is told when the pointer rests on it. */
  tooltip?: string;
}

/** Why a widget has no figure, in place of one. */
export interface Missing {
  missing: string;
}

export const isMissing = (reading: Reading | Missing): reading is Missing => "missing" in reading;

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
  run: "When the run starts",
};

/** Why a widget is empty: when it will not be, or what kept it from having something. */
export function reasonFor(kind: WidgetKind, simulation: Simulation, results: Results | null): string {
  if (simulation.status === "running") return firstShown[kind];
  const missing = results?.reliability.warnings.find((warning) => warning.kind === "missingAnalysis");
  if ((kind === "themes" || kind === "report") && missing) return missing.message;
  if (kind === "tone" && results) return nobodyFelt;
  if (simulation.config.rounds === 0) return "There was no discussion";
  if (simulation.status === "completed") return "There was nothing to count";
  const { round } = simulation.progress;
  const where = round > 0 ? `in round ${Math.min(round + 1, simulation.config.rounds)}` : "before round 1 ended";
  return `The run stopped ${where}`;
}

/** "Up 14 points since the first answers". */
export function sinceFirst(change: number): string {
  const points = Math.round(change * 100);
  if (points === 0) return "No change since the first answers";
  return `${points > 0 ? "Up" : "Down"} ${counted(Math.abs(points), "point", "points")} since the first answers`;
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

/** How much of all replies and reactions one score stands for. Both weigh them alike: see `docs/metrics.md`. */
export function attentionShare(score: number, { engagement }: Results): number {
  const total = engagement.rounds.reduce((sum, round) => sum + 2 * round.replies + round.agrees + 0.5 * round.disagrees, 0);
  return total === 0 ? 0 : Math.min(1, score / total);
}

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

/** Whether a choice shows its first answers because there are no final ones. */
export const isFirstOnly = (decision: Decision): boolean =>
  decision.kind === "choice"
    ? decision.options.every(({ latest }) => latest === null)
    : decision.kind === "scale" && decision.mean === null && decision.baselineMean !== null;

export const meanOf = (decision: Extract<Decision, { kind: "scale" }>): number | null => decision.mean ?? decision.baselineMean;

/** What came of one outcome. */
export function readDecision(decision: Decision, running: boolean): Reading | Missing {
  const first = isFirstOnly(decision) ? "First answers" : null;
  if (decision.kind === "scale") {
    const mean = meanOf(decision);
    if (mean === null) return { missing: running ? "When the run finishes" : "Nobody answered this in a final poll" };
    const change = decision.change === null || Math.abs(decision.change) < 0.05 ? null : `${signed(decision.change, 1)} since the first answers`;
    return {
      figure: plain(mean),
      unit: scaleRange(decision),
      meaning: first ? "Mean of the first answers" : `Mean of ${decision.answered} answers`,
      note: first ? "" : (change ?? "As in the first answers"),
      tooltip: decision.prompt,
    };
  }
  const [top, second] = answersOf(decision);
  if (!top || top.share.count === 0) {
    if (decision.kind === "open" && decision.answered > 0) {
      return { figure: String(decision.answered), unit: "answers", meaning: "In people's own words", note: "Not grouped", tooltip: decision.prompt };
    }
    return { missing: running ? "When the run finishes" : "Nobody answered this in a final poll" };
  }
  const tied = second !== undefined && second.share.count === top.share.count;
  return {
    figure: percent(top.share.share),
    meaning: tied ? `${top.name}, tied with ${second.name}` : top.name,
    note: [ofTotal(top.share), first?.toLowerCase()].filter(Boolean).join(", "),
    tooltip: `${decision.prompt} ${intervalText(top.share)}`,
  };
}

/* Trust */

/** Warnings that say the numbers may be about something else than what was asked. */
const severe: readonly WarningKind[] = ["lowCoverage", "copiedExample", "incomplete", "failedCalls"];

export function readTrust({ reliability }: Results): { word: "Good" | "Fair" | "Low"; reason: string } {
  const { warnings, answered, planned } = reliability;
  if (warnings.length === 0) return { word: "Good", reason: `${answered} of ${planned} answered, and no check found a problem` };
  const worst = warnings.find(({ kind }) => severe.includes(kind));
  return { word: worst ? "Low" : "Fair", reason: (worst ?? warnings[0]).message };
}

export interface Check {
  name: string;
  value: string;
  why: string;
}

/** What was checked about a run, the most telling first. */
export function checksOf({ reliability, mindsChanged, finalSource, support }: Results, sample: boolean): Check[] {
  const { answered, planned, meanConfidence, failedCallRate, failedPollRate, repeatedPosts, unclearAnswers, copiedExamples, keptStances, baselineSpread } =
    reliability;
  const checks: Check[] = [
    { name: "Answered", value: `${answered} of ${planned}`, why: "People who did not answer are not in any share." },
  ];
  if (!sample && failedPollRate !== null) {
    checks.push({ name: "Failed in the last poll", value: percent(failedPollRate), why: "People whose answer to the poll behind these numbers failed." });
  }
  if (mindsChanged?.noise) {
    checks.push({ name: "Answer noise", value: ofTotal(mindsChanged.noise), why: "Views that changed when people were asked twice." });
  }
  checks.push(
    meanConfidence === null
      ? { name: "Mean confidence", value: "None", why: "Nobody said how sure they are." }
      : { name: "Mean confidence", value: percent(meanConfidence), why: "What people said about how sure they are." },
    { name: "Repeated posts", value: percent(repeatedPosts), why: "Copies make a view look more common than it is." },
    isEmpty(support.baseline.support)
      ? { name: "Spread of first views", value: "None", why: "Nobody gave a usable first answer." }
      : { name: "Spread of first views", value: decimal(baselineSpread, 2), why: "Under 0.15, people began with almost the same view." },
    { name: "Answers not understood", value: String(unclearAnswers), why: "They count as missing." },
    { name: "Changes without a reason", value: String(keptStances), why: "The earlier view was kept." },
  );
  if (copiedExamples > 0) {
    checks.push({ name: "Copies of the example", value: String(copiedExamples), why: "The model repeated the format it was shown instead of answering." });
  }
  if (!sample) checks.push({ name: "Failed steps", value: percent(failedCallRate), why: "Answers and other steps that failed after every retry." });
  if (finalSource !== "poll") checks.push({ name: "Final poll", value: "None", why: finalSourceNotes[finalSource] ?? "" });
  return checks;
}

/* All widgets */

const tokensOf = ({ usage }: Simulation): string => `${whole(usage.promptTokens + usage.completionTokens)} tokens`;

function read(widget: Widget, simulation: Simulation, results: Results): Reading | Missing | null {
  const now = asOf(simulation, results);
  switch (widget.kind) {
    case "support": {
      const { latest, change } = results.support;
      if (isEmpty(latest.support)) return { missing: nobodyAnswered };
      return {
        figure: percent(latest.support.share),
        meaning: ofTotal(latest.support),
        note: now ?? (change === null ? "The first answers" : sinceFirst(change)),
        tooltip: intervalText(latest.support),
      };
    }
    case "sentiment": {
      const { mean, baselineMean, label } = results.sentiment;
      if (mean === null) return { missing: nobodyFelt };
      return {
        figure: signed(mean),
        meaning: label ?? "",
        note: now ?? (results.support.change === null ? "The first answers" : baselineMean === null ? "Unknown in the first answers" : `${signed(baselineMean)} in the first answers`),
        tooltip: "On a scale from \u22121 to +1",
      };
    }
    case "agreement": {
      if (isEmpty(results.support.latest.support)) return { missing: nobodyAnswered };
      const { score, label } = results.consensus;
      return { figure: decimal(score, 2), meaning: label, note: now ?? "1 means one shared view", tooltip: "On a scale from 0 to 1" };
    }
    case "changed": {
      if (!results.mindsChanged) return null;
      const { changed, noise } = results.mindsChanged;
      if (isEmpty(changed)) return { missing: nobodyAnswered };
      return {
        figure: String(changed.count),
        unit: `of ${changed.total}`,
        meaning: `${percent(changed.share)} changed their view`,
        note: now ?? (noise ? `${noise.count} changed when asked twice` : "Since the first answers"),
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
      if (!gap) return { figure: "0", unit: "points", meaning: "Support is the same in every segment", note: now ?? "" };
      const { most, least } = gap;
      const counts = most.countsOnly || least.countsOnly;
      const points = Math.round((most.bands.support.share - least.bands.support.share) * 100);
      return {
        // Too few people for a percentage, so the counts stand for themselves.
        figure: counts ? String(most.bands.support.count) : String(points),
        unit: counts ? `of ${most.bands.support.total}` : points === 1 ? "point" : "points",
        meaning: counts ? `support it: ${most.name}` : `${most.name} over ${least.name}`,
        note: counts ? `${ofTotal(least.bands.support)}: ${least.name}` : `${percent(most.bands.support.share)} and ${percent(least.bands.support.share)} support`,
        tooltip: `Most support: ${most.name}. Least: ${least.name}.`,
      };
    }
    case "voices": {
      const [top] = results.voices.top;
      if (!top) return null;
      return {
        figure: percent(attentionShare(top.score, results)),
        meaning: top.name,
        note: now ?? "Share of the attention",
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
      const { word, reason } = readTrust(results);
      return { figure: word, meaning: "", note: reason };
    }
    case "posts":
    case "report":
    case "run":
      return null;
  }
}

/** The emotions people reported, the most common first. */
export const tonesOf = ({ sentiment }: Results) =>
  sentiment.emotions.filter(({ share }) => share.count > 0).sort((a, b) => b.share.count - a.share.count);

/** The figure of a widget, or why there is none. */
export function readingOf(widget: Widget, simulation: Simulation, results: Results | null): Reading | Missing {
  if (widget.kind === "run") {
    if (simulation.sample) return { missing: "No model was called. This example was written by hand." };
    const { calls, durationMs } = simulation.usage;
    if (calls === 0) return { missing: reasonFor("run", simulation, results) };
    return { figure: whole(calls), unit: calls === 1 ? "call" : "calls", meaning: tokensOf(simulation), note: duration(durationMs) };
  }
  if (widget.kind === "segments" && results && results.segments.length < 2) {
    return { missing: "This population is not divided into segments" };
  }
  if (widget.kind === "decisions" && results) {
    const decision = results.decisions[widget.outcome ?? 0];
    if (!decision) return { missing: "No outcomes were defined" };
    return readDecision(decision, simulation.status === "running");
  }
  return (results && read(widget, simulation, results)) ?? { missing: reasonFor(widget.kind, simulation, results) };
}

const ordinals = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"];

/** What a Decisions widget says in a simulation that has no such outcome. */
export const noOutcome = (outcome: number): string => `This simulation has no ${ordinals[outcome]} outcome`;

/** A widget's figure in words, for screen readers. */
export function spoken(reading: Reading | Missing): string {
  if (isMissing(reading)) return reading.missing;
  return [`${reading.figure}${reading.unit ? ` ${reading.unit}` : ""}`, reading.meaning, reading.note].filter(Boolean).join(", ");
}

