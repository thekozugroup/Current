/**
 * Holds the rules of these tests against the engine's. `engine-cases.json` has runs that both read, and
 * `engine-results.json` what the engine makes of them: see `docs/development.md`.
 */
import { describe, expect, test } from "nsh/test";
import type { Action, Agent, AgentState, Answer as Given, Emotion, Issue, Outcome, Results, SimulationConfig, SimulationStatus, Stage } from "../../src/api/types";
import cases from "./engine-cases.json";
import engine from "./engine-results.json";
import { compareRuns, type Answer, type Compared } from "./engine-rules";
import { headlineOf, resultsOf, type Moment, type Recorded } from "./engine-run";

/** What everybody answered at one time, by the place of the person. What a part means when it is left out is in `cases.rs`. */
interface Said {
  stances: (number | "no reply" | null)[];
  moods?: (number | null)[];
  emotions?: (Emotion | null)[];
  confidence?: (number | null)[];
  answers?: Record<string, (Given | null)[]>;
  actions?: Action[];
  copied?: number[];
}
interface Case {
  name: string;
  status: SimulationStatus;
  people?: number;
  planned?: number;
  seed?: number;
  segments?: number[];
  factors?: SimulationConfig["factors"];
  outcomes?: (Pick<Outcome, "id" | "kind" | "prompt"> & Partial<Outcome>)[];
  plannedRounds?: number;
  first: Said;
  again?: Said;
  rounds?: Said[];
  last?: Said;
  themes?: string[];
  posts?: { by: number; round: number; to?: number; theme?: number; unsorted?: boolean; text: string }[];
  reactions?: { by: number; round: number; to: number; kind: "agree" | "disagree" }[];
  open?: { outcome: string; by: number; text: string; group?: string; unsorted?: boolean }[];
  steps?: number;
  failedSteps?: number;
  report?: boolean;
}

const person = (at: number): string => `person-${at + 1}`;
const post = (at: number): string => `post-${at + 1}`;
const theme = (at: number): string => `theme-${at + 1}`;

/** The states of a moment. Nobody asked those for whom there is no place. */
function statesOf(said: Said, stage: Stage, round: number, closed: string[]): Answer[] {
  return said.stances.map((stance, at): Answer => {
    if (stance === "no reply") return null;
    const sentiment = said.moods ? said.moods[at] : stance;
    const emotion = said.emotions ? said.emotions[at] : "neutral";
    const confidence = said.confidence ? said.confidence[at] : 0.6;
    const answers: AgentState["answers"] = {};
    for (const [id, all] of Object.entries(said.answers ?? {})) if (all[at] !== null) answers[id] = all[at];
    const action = said.actions?.[at] ?? "pass";
    const open = Object.entries({ stance, sentiment, emotion, confidence }).flatMap(([name, value]) => (value === null ? [name] : []));
    const unanswered = closed.filter((id) => answers[id] === undefined);
    // Those who were not online were not asked.
    const unclear = stage !== "round" ? [...open, ...unanswered] : action === "idle" ? [] : open;
    return { agentId: person(at), stage, round, stance, sentiment, emotion, confidence, action, answers, reason: "", keptStance: false, unclear, copiedExample: !!said.copied?.includes(at) };
  });
}

const report: Results["report"] = { headline: "What people think", summary: "", findings: [], risks: [], recommendations: [], confidenceNote: "", leftOut: 0 };
const noReplies = (said: Said | undefined, phase: Issue["phase"]): Issue[] =>
  (said?.stances ?? []).flatMap((stance, at) => (stance === "no reply" ? [{ phase, round: null, agentId: person(at), message: "No reply.", remoteText: null }] : []));

/** A run as it is stored. */
function recorded(run: Case): Recorded & { config: SimulationConfig } {
  const people = run.people ?? run.first.stances.length;
  const segments = (run.segments ?? []).map((_, at) => ({ id: `segment-${at + 1}`, name: `Segment ${at + 1}`, description: "", share: 0 }));
  const segmentOf = (run.segments ?? []).flatMap((size, at) => Array.from({ length: size }, () => segments[at].id));
  const outcomes = (run.outcomes ?? []).map((outcome): Outcome => ({ options: [], scaleMin: null, scaleMax: null, minLabel: null, maxLabel: null, ...outcome }));
  const closed = outcomes.filter(({ kind }) => kind !== "open").map(({ id }) => id);
  const rounds = run.rounds ?? [];
  const at = (said: Said, stage: Stage, round: number): Moment => ({ stage, round, events: [], states: statesOf(said, stage, round, closed) });
  return {
    id: run.name,
    status: run.status,
    config: {
      question: "", proposition: "", context: "", factors: run.factors ?? [], population: { size: run.planned ?? people, segments }, outcomes, events: [],
      rounds: run.plannedRounds ?? 0, providerId: null, model: "", temperature: 0, concurrency: 1, activeShare: 1, stabilityCheck: true, seed: run.seed ?? null,
    },
    agents: Array.from({ length: people }, (_, index): Agent => ({
      id: person(index), name: `Person ${index + 1}`, age: 40, occupation: "Baker", location: "", traits: [], bio: "", influence: 0.5, activity: 0.5, segmentId: segmentOf[index] ?? null,
    })),
    moments: [at(run.first, "baseline", 0), ...rounds.map((said, index) => at(said, "round", index + 1)), ...(run.last ? [at(run.last, "final", rounds.length)] : [])],
    again: run.again ? statesOf(run.again, "stability", 0, closed) : [],
    posts: (run.posts ?? []).map((one, index) => ({
      id: post(index), agentId: person(one.by), round: one.round, parentId: one.to === undefined ? null : post(one.to), content: one.text,
      themeId: one.theme === undefined ? null : theme(one.theme), unsorted: !!one.unsorted,
    })),
    reactions: (run.reactions ?? []).map(({ by, to, kind }) => ({ agentId: person(by), postId: post(to), kind })),
    themes: (run.themes ?? []).map((title, index) => ({ id: theme(index), title, summary: "" })),
    openAnswers: (run.open ?? []).map(({ outcome, by, text, group, unsorted }) => ({ outcomeId: outcome, agentId: person(by), text, group: group ?? null, unsorted: !!unsorted })),
    usage: { calls: 0, steps: run.steps ?? 0, failedCalls: run.failedSteps ?? 0, promptTokens: 0, completionTokens: 0, durationMs: 0 },
    issues: [...noReplies(run.first, "baseline"), ...rounds.flatMap((said) => noReplies(said, "baseline")), ...noReplies(run.last, "final")],
    report: run.report ? report : null,
  };
}

/** Every value that differs, by its place, so that a rule which drifts is named and not only noticed. */
function differences(ours: unknown, theirs: unknown, place = ""): string[] {
  if (ours !== null && theirs !== null && typeof ours === "object" && typeof theirs === "object") {
    const keys = [...new Set([...Object.keys(ours), ...Object.keys(theirs)])];
    return keys.flatMap((key) => differences((ours as Record<string, unknown>)[key], (theirs as Record<string, unknown>)[key], `${place}.${key}`));
  }
  return ours === theirs ? [] : [`${place}: ${JSON.stringify(ours)}, and the engine says ${JSON.stringify(theirs)}`];
}

const runs = new Map(
  (cases.runs as unknown as Case[]).map((run) => {
    const stored = recorded(run);
    return [run.name, { id: run.name, config: stored.config, results: resultsOf(stored)! } satisfies Compared];
  }),
);

describe("these tests and the engine make the same of", () => {
  test("every run", () => {
    expect([...runs.keys()].sort()).toEqual(Object.keys(engine.runs).sort());
    for (const [name, { results }] of runs) expect([name, ...differences(results, (engine.runs as Record<string, unknown>)[name])]).toEqual([name]);
  });
  test("its row in the list", () => {
    for (const [name, { results }] of runs) expect([name, ...differences(headlineOf(results), (engine.headlines as Record<string, unknown>)[name])]).toEqual([name]);
  });
  test("every comparison of two", () => {
    expect(cases.comparisons).toHaveLength(Object.keys(engine.comparisons).length);
    for (const [a, b] of cases.comparisons) {
      const name = `${a} / ${b}`;
      expect([name, ...differences(compareRuns(runs.get(a)!, runs.get(b)!), (engine.comparisons as Record<string, unknown>)[name])]).toEqual([name]);
    }
  });
});
