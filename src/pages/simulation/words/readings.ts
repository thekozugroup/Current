/** What each subject says in a few words, from the results. */
import type { Results, Simulation } from "../../../api/types";
import { duration, emotionNames, everyone, intervalText, isEmpty, nobodyAnswered, nobodyFelt, ofTotal, pointName } from "../../../viz/format";
import { counted, decimal, percent, plain, signed, whole } from "../../../ui/numbers";
import { readChecks } from "./checks";
import { noOutcomes, readDecision } from "./decisions";
import { drewText } from "./drew";
import { tonesOf } from "./moods";
import { behind, ifInDoubt, isMissing, type Missing, type Reading, sinceFirstOnWidget } from "./reading";
import { chanceNote, isMoodNoise, mayBeChance, noClearChange } from "../../../viz/noise";
import { asOf, asOfInShort, reasonFor, sampleModel } from "./run";
import { noSegments, readSegments } from "./segments";
import type { Topic } from "./subject";

/** What the figure of a leading voice is. */
export const weightedShare = "Share of responses, weighted";

const tokensOf = ({ usage }: Simulation): string => `${whole(usage.promptTokens + usage.completionTokens)} tokens`;

/** Why support has no change to tell. */
const noChange = ({ opinion }: Results): string => (opinion.length < 2 ? "The first answers" : "No clear first answers");

function read(topic: Topic, simulation: Simulation, results: Results): Reading | Missing | null {
  const now = asOf(simulation, results);
  switch (topic.kind) {
    case "support": {
      const { latest, change, changeBeyondNoise, responses } = results.support;
      if (isEmpty(latest.support)) return behind({ missing: nobodyAnswered }, responses);
      const reading = {
        figure: percent(latest.support.share),
        meaning: ofTotal(latest.support),
        ...(now !== null ? { note: now } : change === null ? { note: noChange(results) } : sinceFirstOnWidget(change, changeBeyondNoise)),
        tooltip: intervalText(latest.support),
      };
      return behind(reading, responses);
    }
    case "sentiment": {
      const { mean, baselineMean, label, responses } = results.sentiment;
      if (mean === null) return behind({ missing: nobodyFelt }, responses);
      const scale = "On a scale from \u22121 to +1";
      const reading = { figure: signed(mean), meaning: label ?? "" };
      // Without the first answers to compare with, the note has no place for the scale.
      if (now !== null || results.opinion.length < 2) return behind({ ...reading, note: now ?? "The first answers", tooltip: scale }, responses);
      const first = baselineMean === null ? "unknown" : signed(baselineMean);
      if (isMoodNoise(results.sentiment)) {
        const note = `First\u00a0answers:\u00a0${first}. Change ${mayBeChance}`;
        return behind({ ...reading, note, shortNote: noClearChange, tooltip: scale, spokenNote: `${first} in the first answers. The change ${mayBeChance}` }, responses);
      }
      return behind({ ...reading, note: `\u22121 to +1. First\u00a0answers:\u00a0${first}`, shortNote: `First\u00a0answers:\u00a0${first}`, spokenNote: `${scale.toLowerCase()}, ${first} in the first answers` }, responses);
    }
    case "agreement": {
      const { score, label } = results.consensus;
      if (score === null) return { missing: nobodyAnswered };
      const reading = { figure: decimal(score, 2), meaning: label, note: now ?? "1 means one shared view", shortNote: now === null ? "1 is one view" : undefined, tooltip: "On a scale from 0 to 1" };
      return behind(reading, ifInDoubt(results.support.responses));
    }
    case "changed": {
      if (!results.mindsChanged) return null;
      const { changed, noise, detectable } = results.mindsChanged;
      if (isEmpty(changed)) return { missing: nobodyAnswered };
      const { responses, baselineResponses } = results.support;
      // Someone may be missing from the end or from the start, and either could change who moved.
      const doubted = ifInDoubt(responses) ?? ifInDoubt(baselineResponses);
      const uncertain = detectable === false && doubted === null && changed.count > 0;
      const unprompted = noise ? `${noise.count} changed with no discussion` : "Since the first answers";
      const reading = {
        figure: String(changed.count),
        unit: `of ${changed.total}`,
        meaning: `${percent(changed.share)} of people`,
        note: now ?? (uncertain ? `${chanceNote}: ${unprompted}` : unprompted),
        shortNote: now !== null ? undefined : uncertain ? chanceNote : noise ? `${noise.count} with no discussion` : undefined,
        tooltip: intervalText(changed),
      };
      return behind(reading, doubted);
    }
    case "opinion": {
      const last = results.opinion.at(-1);
      if (!last || (results.opinion.length < 2 && simulation.status === "running")) return null;
      const { support } = last.bands;
      if (isEmpty(support)) return { missing: nobodyAnswered };
      return { figure: percent(support.share), meaning: `support, ${ofTotal(support)}`, note: now ?? pointName(last) };
    }
    case "decisions": {
      const decision = results.decisions[topic.outcome ?? 0];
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
      const { emotionResponses } = results.sentiment;
      if (!top) return everyone(emotionResponses) > 0 ? behind({ missing: nobodyFelt }, emotionResponses) : null;
      const reading = { figure: percent(top.share.share), meaning: emotionNames[top.emotion], note: now ?? `${ofTotal(top.share)} people`, tooltip: intervalText(top.share) };
      return behind(reading, emotionResponses);
    }
    case "segments": {
      if (results.segments.length < 2) return null;
      if (isEmpty(results.support.latest.support)) return { missing: nobodyAnswered };
      return behind(readSegments(results.segments, now), ifInDoubt(results.support.responses));
    }
    case "voices": {
      const [top] = results.voices.top;
      if (!top) return null;
      return {
        figure: percent(top.share),
        meaning: top.name,
        note: now ?? weightedShare,
        tooltip: drewText(top),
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

/** The figure on a subject, or why there is none. */
export function readingOf(topic: Topic, simulation: Simulation, results: Results | null): Reading | Missing {
  if (topic.kind === "run") {
    if (simulation.sample) return { missing: sampleModel };
    const { calls, durationMs } = simulation.usage;
    if (calls === 0) return { missing: reasonFor("run", simulation, results) };
    return { figure: whole(calls), unit: calls === 1 ? "call" : "calls", meaning: tokensOf(simulation), note: duration(durationMs) };
  }
  if (topic.kind === "segments" && results && results.segments.length < 2) {
    return { missing: noSegments };
  }
  if (topic.kind === "decisions" && results) {
    const decision = results.decisions[topic.outcome ?? 0];
    if (!decision) return { missing: noOutcomes };
    return readDecision(decision, simulation.status === "running");
  }
  const reading = results && read(topic, simulation, results);
  if (!reading) return { missing: reasonFor(topic.kind, simulation, results) };
  // Many of them say up to where the numbers go.
  const point = asOf(simulation, results);
  return !isMissing(reading) && point !== null && reading.note === point ? { ...reading, shortNote: asOfInShort(simulation, results) } : reading;
}

/** Whether a run that goes on has nothing on a subject so far. */
export function isToCome(topic: Topic, simulation: Simulation, results: Results): boolean {
  if (simulation.status !== "running") return false;
  switch (topic.kind) {
    case "posts":
      return results.notablePosts.length === 0;
    // Its place is kept, as it leads the page once it is written.
    case "report":
    case "opinion":
    case "run":
    case "decisions":
    case "segments":
      return false;
    default:
      return read(topic, simulation, results) === null;
  }
}

/** What is worked out from people's views on the statement, besides support. */
const fromViews: readonly Topic["kind"][] = ["opinion", "changed", "agreement", "segments"];

/**
 * Why a run that is over has nothing on a subject that needs room of its own, as in "stopped after round 2 of 6", or
 * `null`. A figure that is missing keeps its place, as its absence says something about the answers.
 */
export function whyNothing(topic: Topic, simulation: Simulation, results: Results): string | null {
  if (simulation.status === "running") return null;
  const { kind } = topic;
  const inSentence = (reason: string) => reason.charAt(0).toLowerCase() + reason.slice(1);
  // The widget of support says it for all that is made of the views.
  if (fromViews.includes(kind) && isEmpty(results.support.latest.support) && isMissing(readingOf(topic, simulation, results))) return inSentence(nobodyAnswered);
  const isMissingHere =
    (kind === "report" && results.report === null) ||
    (kind === "themes" && results.themes.items.length === 0) ||
    (kind === "posts" && results.notablePosts.length === 0);
  if (!isMissingHere) return null;
  return inSentence(reasonFor(kind, simulation, results));
}

/** Whether a widget has no figure in this simulation, now or later, so that one sentence in a small one is enough. */
export function isSpare(topic: Topic, simulation: Simulation, results: Results): boolean {
  if (simulation.status === "running" || topic.kind === "report" || topic.kind === "posts") return false;
  if (topic.kind === "decisions" && topic.outcome === null) return false;
  return isMissing(readingOf(topic, simulation, results));
}
