/** What each subject says in a few words, from the results. */
import type { Results, Simulation } from "../../../api/types";
import { duration, emotionNames, intervalText, isEmpty, nobodyAnswered, nobodyFelt, ofTotal, pointName } from "../../../viz/format";
import { counted, decimal, percent, plain, signed, whole } from "../../../ui/numbers";
import { readChecks } from "./checks";
import { noOutcomes, readDecision } from "./decisions";
import { drewText } from "./drew";
import { tonesOf } from "./moods";
import { behind, inShort, isMissing, type Missing, type Reading, sinceFirstOnWidget } from "./reading";
import { asOf, reasonFor, sampleModel } from "./run";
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
      if (!top) return null;
      return { figure: percent(top.share.share), meaning: emotionNames[top.emotion], note: now ?? `${ofTotal(top.share)} people`, tooltip: intervalText(top.share) };
    }
    case "segments": {
      if (results.segments.length < 2) return null;
      if (isEmpty(results.support.latest.support)) return { missing: nobodyAnswered };
      return readSegments(results.segments, now);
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
  return (results && read(topic, simulation, results)) ?? { missing: reasonFor(topic.kind, simulation, results) };
}

/** Whether there is nothing to say on a subject in this simulation, now or later, so that one sentence in a small widget is enough. */
export function isSpare(topic: Topic, simulation: Simulation, results: Results): boolean {
  if (simulation.status === "running") return false;
  if (topic.kind === "report") return results.report === null;
  if (topic.kind === "posts") return results.notablePosts.length === 0;
  if (topic.kind === "decisions" && topic.outcome === null) return results.decisions.length === 0;
  return isMissing(readingOf(topic, simulation, results));
}

const ordinals = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"];

/** What a Decisions widget says in a simulation that has no such outcome. */
export const noOutcome = (outcome: number): string => `This simulation has no ${ordinals[outcome]} outcome`;
