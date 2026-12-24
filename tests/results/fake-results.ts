/**
 * Stands in for the core in tests of the results: everything `fakeCore()` answers, and on top of it a space
 * with simulations that have run, are running, or ended early. The people, their views and their posts come
 * from a seeded generator, and the results are counted from them by the engine's rules, so every number on
 * screen agrees with the graph. `.live/results.test.tsx` runs on the real core.
 */
import type { Transport } from "../../src/api/client";
import type {
  Action,
  Agent,
  AgentDetail,
  AgentState,
  Decision,
  Emotion,
  Follow,
  Graph,
  GraphFrame,
  Headline,
  NotablePost,
  NotableReason,
  Outcome,
  Phase,
  PostView,
  Progress,
  Provider,
  Quote,
  Responses,
  Results,
  RouteName,
  Routes,
  RunState,
  Segment,
  Simulation,
  SimulationStatus,
  SimulationSummary,
  Space,
  Stage,
  ThemeResult,
  Usage,
} from "../../src/api/types";
import { copyName, fakeCore, KEY_REFUSED } from "../fake-core";
import {
  average,
  bandOf,
  bandsOf,
  beyondNoise,
  changeOf,
  compareRuns,
  consensusOf,
  isMany,
  known,
  leaderOf,
  leadOf,
  meanOf,
  median,
  mindsChangedOf,
  moodsOf,
  polarizationOf,
  responsesOf,
  round as rounded,
  sentimentLabel,
  shareOf,
  SMALL_SEGMENT,
  spreadOf,
  warningsOf,
  type Answer,
  type Asked,
  type Compared,
} from "./engine-rules";
import { refusals } from "../engine-sentences";
import { caveat, endNotSaved, progress, serverError } from "./engine-sentences";

/** One simulation of the fake. What is left out has the values of an ordinary finished run. */
export interface FakeRun {
  name: string;
  status?: SimulationStatus;
  people?: number;
  rounds?: number;
  segments?: number;
  outcomes?: number;
  /** For a run that has not finished: the last round with answers. 0 is the first answers, -1 nothing yet. */
  reached?: number;
  /** Set for a run that ended while the round after `reached` was under way: some people had answered in it. */
  midRound?: boolean;
  /** For a run that ended during its first or its final poll: how many people it had not asked yet, the last ones. */
  notReached?: number;
  /** For a run that failed: set when the endpoint refused its key. It had a server error otherwise. */
  refused?: boolean;
  /** Set for a run that is over while its end cannot be stored. With a `pace` it gets there with the answers of its final poll. */
  unsaved?: boolean;
  /** Set for a run that asked otherwise than the others: its scale has other ends, and its last question is one that only it asks. */
  otherQuestions?: boolean;
  /** For a run that has not finished: what it is doing. */
  phase?: Phase;
  /** How far people move towards the statement in all, on the scale of a stance. */
  drift?: number;
  /** How far the segments start from each other, on the scale of a stance. */
  apart?: number;
  /** Whether the model wrote its themes and report. */
  analysis?: boolean;
  /** How many posts, and answers in free text, the model could not sort. */
  unsorted?: { posts?: number; answers?: number };
  /** How many sentences of its report were taken out. */
  leftOut?: number;
  /** Set for a run whose people answered only its open question clearly: every number is absent. */
  silent?: boolean;
  /** People of a run who answered, but not in a form the engine could read, and who did not reply at all. */
  unclear?: Unclear;
  /** Set for a run stored before the core counted who is missing: the summary behind the table lacks the counts. The results are worked out anew. */
  uncounted?: boolean;
  /** Whether it is the example that was written by hand. */
  sample?: boolean;
  /** For a draft: how it stands once another window or an agent ran it, which happens after `ELSEWHERE_AFTER`. */
  elsewhere?: "running" | "completed" | "cancelled";
  /** How many progress requests a running simulation takes for each step. It stands still without this. */
  pace?: number;
}

/** How many people are missing from a question. The clear answers to the first outcome are then all its first option. */
export interface Unclear {
  /** Never took a clear position on the statement. One more takes theirs in round 2. */
  views?: number;
  /** Of `views`, how many did not reply to the polls at all. */
  noReply?: number;
  /** Gave no clear answer to the first outcome, or did not reply. */
  outcome?: number;
  /** Never said clearly how they feel. */
  mood?: number;
}

export interface ResultsScenario {
  runs?: FakeRun[];
  /** How many endpoints there are, up to 3. The simulations use the first. */
  endpoints?: number;
  /** Called with every route that is asked for, and what is asked. */
  onRequest?: (route: RouteName, body: string) => void;
}

/** How long after the start of the app a draft is run somewhere else: after it was opened, and before the lists are read again. */
const ELSEWHERE_AFTER = 8_000;

export const SPACE = "Harbour district";
const now = "2026-01-05T09:00:00Z";
const day = (index: number): string => `2026-01-${String(10 + index).padStart(2, "0")}T14:30:00Z`;

const random = (start: number) => {
  let seed = start;
  return (): number => {
    seed = (seed + 0x6d2b79f5) | 0;
    let value = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) / 4294967296;
  };
};
const clamp = (value: number, low = -1, high = 1): number => Math.min(high, Math.max(low, value));

const firstNames = ["Ada", "Bram", "Chidi", "Dora", "Emre", "Freya", "Goran", "Hana", "Ivo", "Jonna", "Kofi", "Lena", "Milan", "Nadia", "Oskar", "Petra"];
const lastNames = ["Aalto", "Berg", "Castell", "Dahl", "Eriksen", "Fontaine", "Grieg", "Holt", "Ibsen", "Jansen", "Kovac", "Lind", "Moreau"];
const occupations = ["Baker", "Bus driver", "Teacher", "Shop owner", "Nurse", "Retired engineer", "Courier", "Student", "Architect"];
const segmentNames = [
  "Residents", "Shop owners", "Commuters", "Delivery drivers", "Parents with young children", "Harbour workers",
  "Students", "Older residents", "Restaurant staff", "Cyclists", "Visitors from nearby towns", "Disability advocates",
];
const emotions: Emotion[] = ["enthusiastic", "hopeful", "curious", "neutral", "skeptical", "anxious", "frustrated", "angry"];
const statements: Record<"support" | "neutral" | "oppose", string[]> = {
  support: [
    "My street would finally be quiet enough to open a window at night.",
    "I walk that way every day. Fewer cars would make it faster and safer.",
    "People stay longer where they can sit outside, and they buy more when they stay.",
  ],
  neutral: [
    "I would like to see how the first month goes before I decide.",
    "It depends on where the buses stop. Nobody has told us that yet.",
    "It makes little difference to me, as long as the side streets stay open.",
  ],
  oppose: [
    "Half of my deliveries come before nine. Where would the vans stop?",
    "The traffic will move to our street, and nobody asked us.",
    "I work late and there is no bus after eleven.",
  ],
};
const themeNames = [
  ["Where deliveries stop", "Shops and couriers ask for a place to unload in the morning."],
  ["A quieter street", "People expect less noise and more room to sit outside."],
  ["Buses after eleven", "Those who work late see no other way home."],
];

const choice = (prompt: string, options: string[]) => ({ kind: "choice" as const, prompt, options, scaleMin: null, scaleMax: null, minLabel: null, maxLabel: null });
const scale = (prompt: string, scaleMin: number, scaleMax: number, minLabel: string, maxLabel: string) => ({ kind: "scale" as const, prompt, options: [], scaleMin, scaleMax, minLabel, maxLabel });
const open = (prompt: string) => ({ ...choice(prompt, []), kind: "open" as const });
const outcomeList: Outcome[] = [
  choice("What would you do on the first Saturday?", ["Walk or cycle in", "Take the bus", "Drive to another area", "Stay at home"]),
  scale("How fair is the plan to people like you?", 0, 10, "Not fair at all", "Completely fair"),
  open("What is the one thing that would change your mind?"),
  choice("Which opening hours should shops keep?", ["As today", "Open earlier", "Open later"]),
  scale("How would your spending in the area change?", -3, 3, "Much less", "Much more"),
  choice("Who should decide about the next step?", ["The council", "Residents", "Shop owners"]),
  open("What would you tell a neighbour about it?"),
  scale("How likely are you to come to the public meeting?", 1, 5, "Not likely", "Very likely"),
].map((outcome, index) => ({ ...outcome, id: `outcome-${index + 1}` }));

const news = "The council publishes traffic counts from a trial week.";
const proposition = "Harbour Street should be closed to cars.";

/** The one factor that the simulations differ in. */
const closures = ["Every day from 10 to 22", "Weekends only", "Every day, with loading bays", "Every night from 20 to 6", "Every day in summer"];

const scoreOf = ({ replies, agrees, disagrees }: Pick<PostView, "replies" | "agrees" | "disagrees">): number => replies * 2 + agrees + disagrees / 2;

/** The posts that drew the most, each once, for the first reason that holds. */
function notableOf(posts: PostView[]): NotablePost[] {
  const ranked = posts.filter((post) => scoreOf(post) > 0).sort((a, b) => scoreOf(b) - scoreOf(a) || a.seq - b.seq);
  const found = new Map<PostView, NotableReason>();
  const reasons: [NotableReason, (post: PostView) => number][] = [
    ["mostReplies", ({ replies }) => replies],
    ["mostAgreement", ({ agrees }) => agrees],
    ["mostDisagreement", ({ disagrees }) => disagrees],
  ];
  for (const [reason, count] of reasons) {
    const most = Math.max(0, ...ranked.map(count));
    const holders = ranked.filter((post) => most > 0 && count(post) === most);
    const post = holders.find((one) => !found.has(one));
    if (post) found.set(post, reason);
  }
  for (const post of ranked) if (found.size < 5 && !found.has(post)) found.set(post, "nextByScore");
  return [...found].map(([{ id, agentId, agentName, occupation, round, content, stance, replies, agrees, disagrees }, reason]) => ({
    postId: id, reason, agentId, agentName, occupation, round, text: content, stance, replies, agrees, disagrees,
  }));
}

/** The first answers when everyone is asked the same again: a tenth of the people, those closest to another view, give that one. */
function askAgain(first: Answer[], seed: number): Answer[] {
  const next = random(seed);
  const toOther = (stance: number): number => Math.abs(Math.abs(stance) - 0.2);
  const views = known(first).filter(({ stance }) => stance !== null).sort((a, b) => toOther(a.stance!) - toOther(b.stance!));
  const unsure = new Set(views.slice(0, Math.round(views.length * 0.1)).map(({ agentId }) => agentId));
  return first.map((state) => {
    if (!state) return state;
    const { stance, sentiment } = state;
    const by = (next() - 0.5) * 0.1;
    const given = (view: number): number => {
      // To the other side of the limit it is closest to, or about the same.
      if (unsure.has(state.agentId)) return Math.sign(view || 1) * (Math.abs(view) > 0.2 ? 0.18 : 0.22);
      return bandOf(view + by) === bandOf(view) ? clamp(view + by) : view;
    };
    return { ...state, stage: "stability", stance: stance && given(stance), sentiment: sentiment && clamp(sentiment + by), action: "pass" };
  });
}

/** The whole run, of which a simulation shows what it has reached. */
interface World {
  agents: Agent[];
  segments: Segment[];
  layout: Graph["layout"];
  follows: Follow[];
  /** The first answers, each round, and the final poll when there was a discussion. */
  points: { stage: Stage; round: number; events: string[]; states: Answer[] }[];
  /** The first answers once more, which nobody shows but the engine measures noise with. */
  again: Answer[];
  posts: PostView[];
  reactions: { fromId: string; toId: string; kind: "agree" | "disagree"; postId: string; round: number }[];
  outcomes: Outcome[];
}

function buildWorld(id: string, run: Run["run"], seed: number): World {
  const next = random(seed);
  const pick = <T,>(list: readonly T[]): T => list[Math.floor(next() * list.length)];
  const segments = segmentNames.slice(0, run.segments).map((name, index) => ({
    id: `segment-${index + 1}`,
    name,
    description: `${name} of the harbour district.`,
    share: 100 / run.segments,
  }));
  const groups = Math.max(1, segments.length);
  const agents = Array.from({ length: run.people }, (_, index): Agent => ({
    id: `${id}-person-${index + 1}`,
    name: `${firstNames[index % firstNames.length]} ${lastNames[(index + Math.floor(index / firstNames.length)) % lastNames.length]}`,
    age: 18 + Math.floor(next() * 60),
    occupation: pick(occupations),
    location: "Harbour district",
    traits: ["Directly affected", "Says little"],
    bio: "Has lived near Harbour Street for eleven years and passes it twice a day.",
    influence: next(),
    activity: next(),
    segmentId: segments.length === 0 ? null : segments[index % groups].id,
  }));
  const follows = agents.flatMap((agent, index) =>
    [1, 3, 8]
      .map((step) => agents[(index + step * groups) % agents.length])
      .filter((other) => other.id !== agent.id)
      .map((other) => ({ followerId: agent.id, followeeId: other.id })),
  );
  const layout = agents.map((agent, index) => {
    const turn = (2 * Math.PI * (index % groups)) / groups;
    const reach = groups > 1 ? 0.68 : 0;
    const [angle, distance] = [next() * 2 * Math.PI, Math.sqrt(next()) * (groups > 1 ? 0.24 : 0.8)];
    return {
      agentId: agent.id,
      x: 0.5 + (Math.cos(turn) * reach + Math.cos(angle) * distance) / 2,
      y: 0.5 + (Math.sin(turn) * reach + Math.sin(angle) * distance) / 2,
      followers: follows.filter(({ followeeId }) => followeeId === agent.id).length,
    };
  });

  const { views = 0, noReply = 0, outcome: unread = 0, mood = 0 } = run.unclear;
  // Those without a clear view are the first people, so that they also write and are written to.
  const hasView = (index: number, stage: Stage, round: number): boolean =>
    index >= views && !(views > 0 && index === views && views < run.people && (stage === "baseline" || round < 2));
  const replied = (index: number): boolean => index < views - noReply || index >= views;
  const outcomes = outcomeList.slice(0, run.outcomes).map((outcome, index, { length }): Outcome => {
    if (!run.otherQuestions) return outcome;
    if (index === length - 1) return { ...outcome, prompt: "What would you tell the council?" };
    return outcome.kind === "scale" ? { ...outcome, scaleMin: 1, scaleMax: 5 } : outcome;
  });
  const closed = outcomes.filter(({ kind }) => kind !== "open").map(({ id }) => id);
  const start = agents.map((_, index) => clamp(next() * 1.9 - 0.95 + (((index % groups) % 3) - 1) * run.apart));
  const answersFor = (index: number, stance: number): AgentState["answers"] => {
    const answers: AgentState["answers"] = {};
    for (const outcome of outcomes) {
      if (unread > 0 && outcome === outcomes[0]) {
        if (index >= unread) answers[outcome.id] = outcome.options[0];
        continue;
      }
      const position = clamp((1 - stance) / 2 + (next() - 0.5) * 0.4, 0, 0.999);
      if (outcome.kind === "choice") answers[outcome.id] = outcome.options[Math.floor(position * outcome.options.length)];
      if (outcome.kind === "scale") {
        answers[outcome.id] = Math.round(outcome.scaleMax! - position * (outcome.scaleMax! - outcome.scaleMin!));
      }
    }
    return answers;
  };
  const stateAt = (index: number, stage: Stage, round: number, action: Action): AgentState => {
    const part = run.rounds === 0 ? 0 : round / run.rounds;
    const wobble = round === 0 ? 0 : (next() - 0.5) * 0.12;
    const stance = clamp(start[index] + run.drift * part * (0.5 + agents[index].activity) + wobble);
    const confidence = 0.5 + next() * 0.4;
    const answers = stage === "round" ? {} : answersFor(index, stance);
    const takesSide = !run.silent && hasView(index, stage, round);
    const state: AgentState = {
      agentId: agents[index].id,
      stage,
      round,
      stance: takesSide ? stance : null,
      sentiment: index < mood ? null : clamp(stance * 0.7),
      emotion: index < mood ? null : emotions[Math.min(7, Math.floor(((1 - stance) / 2) * 8))],
      confidence,
      action,
      answers,
      reason: pick(statements[bandOf(stance)]),
      keptStance: stage === "round" && round === 1 && (index === 3 || index === 4),
      unclear: [...(takesSide ? [] : ["stance"]), ...(index < mood ? ["sentiment", "emotion"] : []), ...(stage === "round" ? [] : closed.filter((id) => answers[id] === undefined))],
      copiedExample: false,
    };
    if (!run.silent) return state;
    const unclear = ["stance", "sentiment", "emotion", "confidence", ...(stage === "round" ? [] : closed)];
    return { ...state, sentiment: null, emotion: null, confidence: null, answers: {}, unclear };
  };

  const posts: PostView[] = [];
  const reactions: World["reactions"] = [];
  const write = (index: number, round: number, stance: number | null, parent: PostView | null): void => {
    const agent = agents[index];
    if (parent) parent.replies++;
    posts.push({
      id: `${id}-post-${posts.length + 1}`,
      seq: posts.length + 1,
      round,
      agentId: agent.id,
      kind: parent ? "reply" : "post",
      parentId: parent?.id ?? null,
      content: pick(statements[bandOf(stance ?? 0)]),
      themeId: run.analysis && posts.length >= (run.unsorted.posts ?? 0) ? `theme-${(posts.length % 4) + 1}` : null,
      agentName: agent.name,
      occupation: agent.occupation,
      segmentId: agent.segmentId,
      stance,
      parent: parent && { id: parent.id, agentId: parent.agentId, agentName: parent.agentName, excerpt: parent.content },
      replies: 0,
      agrees: 0,
      disagrees: 0,
    });
  };
  const chooseAction = (): Action => {
    const roll = next();
    const limits: [number, Action][] = [[0.12, "post"], [0.38, "reply"], [0.5, "agree"], [0.6, "disagree"], [0.7, "pass"]];
    return limits.find(([limit]) => roll < limit)?.[1] ?? "idle";
  };

  const poll = (stage: Stage, round: number, action: Action): Answer[] =>
    agents.map((_, index) => {
      const state = stateAt(index, stage, round, action);
      return replied(index) ? state : null;
    });
  const first = poll("baseline", 0, "post");
  const points: World["points"] = [{ stage: "baseline", round: 0, events: [], states: first }];
  first.forEach((state, index) => state && write(index, 0, state.stance, null));
  for (let round = 1; round <= run.rounds; round++) {
    const earlier = posts.length;
    const states = agents.map((agent, index) => {
      const state = stateAt(index, "round", round, chooseAction());
      const { action, stance } = state;
      const target = posts[Math.floor(next() * earlier)];
      if (action === "pass" || action === "idle") return state;
      if (action === "post") write(index, round, stance, null);
      // Nobody answers themselves.
      else if (target.agentId === agent.id) return { ...state, action: "pass" as const };
      else if (action === "reply") write(index, round, stance, target);
      else if (action === "agree" || action === "disagree") {
        target[action === "agree" ? "agrees" : "disagrees"]++;
        reactions.push({ fromId: agent.id, toId: target.agentId, kind: action, postId: target.id, round });
      }
      return state;
    });
    points.push({ stage: "round", round, events: round === 3 ? [news] : [], states });
  }
  if (run.rounds > 0) points.push({ stage: "final", round: run.rounds, events: [], states: poll("final", run.rounds, "pass") });
  return { agents, segments, layout, follows, points, again: askAgain(first, seed + 1_000), posts, reactions, outcomes };
}

const quotesOf = (posts: PostView[], count: number): Quote[] =>
  posts
    .slice(0, count)
    .map(({ agentId, agentName, content, id, round, stance }) => ({ agentId, agentName, text: content, postId: id, round, stance }));

const pointLabel = (stage: Stage, round: number): string => (stage === "baseline" ? "Start" : stage === "final" ? "Final poll" : `Round ${round}`);

/** One simulation with everything it has reached. */
class Run {
  readonly id: string;
  readonly run: Required<Omit<FakeRun, "elsewhere">> & Pick<FakeRun, "elsewhere">;
  readonly world: World;
  status: SimulationStatus;
  revision = 1;
  providerId: string | null = null;
  private phase: Phase;
  /** How many of the world's points have answers. */
  private points: number;
  private asked = 0;

  constructor(
    run: FakeRun,
    private index: number,
    private spaceId: string,
  ) {
    this.id = `run-${index + 1}`;
    this.run = {
      status: "completed",
      people: 28,
      rounds: 6,
      segments: 3,
      outcomes: 3,
      reached: 0,
      phase: "rounds",
      drift: 0.35,
      apart: 0.12,
      analysis: true,
      refused: false,
      notReached: 0,
      unsaved: false,
      unsorted: {},
      leftOut: 0,
      pace: 0,
      silent: false,
      sample: false,
      unclear: {},
      uncounted: false,
      midRound: false,
      otherQuestions: false,
      ...run,
    };
    this.world = buildWorld(this.id, this.run, 40 + index);
    this.status = this.run.status;
    this.phase = this.status === "draft" ? "idle" : this.status === "completed" ? "done" : this.run.phase;
    this.points = this.status === "completed" ? this.world.points.length : this.status === "draft" ? 0 : this.run.reached + (this.run.midRound ? 2 : 1);
  }

  /** How often it was run again. */
  private starts = 0;

  private get reached(): World["points"] {
    const reached = this.world.points.slice(0, this.points);
    const last = reached.at(-1);
    const { notReached, people } = this.run;
    if (!last || notReached === 0) return reached;
    return [...reached.slice(0, -1), { ...last, states: last.states.map((state, index) => (index < people - notReached ? state : undefined)) }];
  }
  private get round(): number {
    return this.reached.at(-1)?.round ?? 0;
  }
  private get posts(): PostView[] {
    return this.points === 0 ? [] : this.world.posts.filter((post) => post.round <= this.round);
  }

  start(): void {
    this.starts++;
    this.status = "running";
    this.phase = "preparing";
    this.points = 0;
    this.asked = 0;
  }

  /** Another window or an agent runs the draft. */
  runElsewhere(): void {
    const { elsewhere, rounds } = this.run;
    if (!elsewhere || this.status !== "draft") return;
    this.status = elsewhere;
    this.revision++;
    this.phase = elsewhere === "completed" ? "done" : "rounds";
    this.points = elsewhere === "completed" ? this.world.points.length : Math.ceil(rounds / 2);
  }

  /** Changes nothing: a test edits only a draft that was run in the meantime. */
  refuse(expected: number | null | undefined): never {
    const message =
      expected !== this.revision
        ? refusals.changed
        : this.status === "running"
          ? refusals.setupRunning
          : refusals.setupFinished;
    throw new Error(JSON.stringify({ code: "conflict", message, fields: [], remoteText: null }));
  }

  /** Lets time pass for a run that moves. */
  tick(): void {
    if (this.status !== "running" || this.unsaved || this.run.pace === 0 || ++this.asked % this.run.pace !== 0) return;
    if (this.run.unsaved && this.points === this.world.points.length - 1 && this.phase !== "final") {
      this.phase = "final";
    } else if (this.points < this.world.points.length) {
      this.points++;
      this.phase = this.points === 1 ? "baseline" : this.points === this.world.points.length ? "final" : "rounds";
    } else if (this.phase !== "report") {
      this.phase = "report";
    } else {
      this.status = "completed";
      this.phase = "done";
    }
  }

  private progress(): Progress {
    const { rounds, people } = this.run;
    const stepDone = this.phase === "baseline" && this.points === 0 ? 9 : this.phase === "baseline" || this.phase === "final" ? people : 0;
    const part = 0.08 + (0.85 * this.points) / (this.world.points.length + 1);
    return {
      phase: this.phase,
      // The rounds behind it. The message names the one under way.
      round: this.round - (this.run.midRound ? 1 : 0),
      totalRounds: rounds,
      stepDone,
      stepTotal: people,
      fraction: this.status === "completed" ? 1 : this.phase === "preparing" ? 0.02 : part,
      message: this.unsaved ?? progress[this.phase]?.(Math.min(rounds, this.round + 1), rounds) ?? "",
    };
  }

  /** The key numbers of a run that is over. */
  private headline(): Headline | null {
    const results = this.status === "running" ? null : this.results();
    if (!results) return null;
    const { support, sentiment, decisions, report } = results;
    const counted = !this.run.uncounted;
    const decision = decisions.find((one) => one.kind === "choice");
    const top = decision?.kind === "choice" ? decision.options.find(({ option }) => option === decision.top) : undefined;
    return {
      support: support.latest.support,
      supportResponses: counted ? support.responses : null,
      supportChange: support.change,
      supportChangeBeyondNoise: counted ? support.changeBeyondNoise : null,
      sentimentResponses: counted ? sentiment.responses : null,
      sentiment: sentiment.mean,
      sentimentLabel: sentiment.label,
      topDecision: decision && top?.latest ? { outcomeId: decision.outcomeId, option: top.option, share: top.latest } : null,
      topDecisionResponses: counted && top?.latest && decision ? decision.responses : null,
      text: report?.headline ?? null,
      // Stored with the counts, and not known in a run from before.
      unusable: counted ? results.reliability.warnings.some((warning) => warning.unusable) : null,
    };
  }

  private usage(): Usage {
    const answers = [...this.reached.flatMap(({ states }) => states), ...(this.points > 0 ? this.world.again : [])].filter((state) => state !== undefined);
    const steps = answers.length;
    const failedCalls = answers.filter((state) => state === null).length;
    const calls = steps - failedCalls;
    return { calls, steps, failedCalls, promptTokens: calls * 730, completionTokens: calls * 112, durationMs: calls * 540 };
  }

  /** What is said while the end of the run cannot be stored. */
  private get unsaved(): string | null {
    const over = this.run.pace === 0 || this.points === this.world.points.length;
    return this.run.unsaved && over && this.status === "running" ? endNotSaved("Your disk is full.") : null;
  }

  state(): RunState {
    return {
      id: this.id,
      status: this.status,
      revision: this.revision,
      progress: this.progress(),
      usage: this.usage(),
      headline: this.headline(),
      endUnsaved: this.unsaved !== null,
      error: this.status !== "failed" ? this.unsaved : this.run.refused ? KEY_REFUSED : serverError,
      errorReason: this.status === "failed" && this.run.refused ? "key_rejected" : null,
      remoteText: this.status === "failed" && !this.run.refused ? "upstream connect error: connection refused (model gpt-5-mini, attempt 4)" : null,
    };
  }

  simulation(): Simulation {
    const { name, people, rounds } = this.run;
    const draft = this.status === "draft";
    return {
      ...this.state(),
      spaceId: this.spaceId,
      name,
      config: {
        question: "How would people around the harbour react if the main street closed to cars?",
        proposition,
        context:
          "Harbour Street carries 9,000 vehicles a day. A tram line runs two streets away, and 46 shops depend on morning deliveries.",
        factors: [
          { id: "factor-1", name: "Closure", value: closures[this.index % closures.length], note: null },
          { id: "factor-2", name: "Buses", value: "Free after 18", note: "On two lines" },
        ],
        population: { size: people, segments: this.world.segments },
        outcomes: this.world.outcomes,
        rounds,
        events: rounds >= 3 ? [{ id: "event-1", round: 3, content: news }] : [],
        providerId: this.providerId,
        model: "gpt-5-mini",
        temperature: 0.8,
        concurrency: 4,
        activeShare: 0.6,
        stabilityCheck: true,
        seed: 40 + this.index,
      },
      proposition: draft ? "" : proposition,
      brief: "",
      providerName: draft ? null : "OpenAI",
      model: draft ? null : "gpt-5-mini",
      sample: this.run.sample ?? false,
      externalKey: null,
      createdAt: now,
      updatedAt: now,
      startedAt: draft ? null : day(this.index).replace("14:30", "14:26"),
      finishedAt: draft || this.status === "running" ? null : day(this.index),
    };
  }

  summary(): SimulationSummary {
    const { config, proposition: _, brief, providerName, model, externalKey, usage, ...rest } = this.simulation();
    return { ...rest, question: config.question, rounds: config.rounds, populationSize: config.population.size };
  }

  /** What came back on a question of a poll. */
  private polled(states: Answer[], clear: (state: AgentState) => boolean, gap?: number): Responses {
    const answers = known(states);
    const read = answers.filter(clear).length;
    const notReached = states.filter((state) => state === undefined).length;
    return responsesOf(read, answers.length - read, states.length - answers.length - notReached, notReached, gap);
  }

  /** `last` is the poll that gives the result. Without one, only the first answers are known. */
  private decision(outcome: Outcome, first: Answer[], last: Answer[] | null, discussed: boolean): Decision {
    const { id: outcomeId, prompt } = outcome;
    const answerOf = (state: Answer) => state?.answers[outcomeId];
    const answersOf = (states: Answer[] | null) => known((states ?? []).map(answerOf));
    const clear = (state: AgentState): boolean => answerOf(state) !== undefined;
    const doubtful = (...polls: (Responses | null)[]): boolean => polls.some((responses) => responses?.inDoubt);
    const asked: Asked = { first, again: this.world.again, latest: last ?? [] };
    const segments = this.world.segments.map(({ id, name }) => {
      const states = last && this.inSegment(id, last);
      return { segment: { segmentId: id, segmentName: name }, answers: answersOf(states), responses: (gap?: number) => states && this.polled(states, clear, gap) };
    });
    if (outcome.kind === "choice") {
      const tally = (answers: (string | number)[]) => outcome.options.map((option) => answers.filter((one) => one === option).length);
      const [before, now] = [tally(answersOf(first)), tally(answersOf(last))];
      const [firstTotal, total] = [answersOf(first).length, answersOf(last).length];
      const responses = last && this.polled(last, clear, leadOf(now));
      const baselineResponses = this.polled(first, clear, leadOf(before));
      const top = leaderOf(now);
      return {
        kind: "choice",
        outcomeId,
        prompt,
        responses,
        baselineResponses,
        options: outcome.options.map((option, index) => {
          const baseline = shareOf(before[index], firstTotal);
          const latest = last && shareOf(now[index], total);
          const change = latest && discussed ? changeOf(baseline, latest) : null;
          const chose = (state: AgentState) => (clear(state) ? Number(answerOf(state) === option) : null);
          return { option, baseline, latest, change, changeBeyondNoise: beyondNoise(asked, change, doubtful(responses, baselineResponses), chose) };
        }),
        top: top === null ? null : outcome.options[top],
        segments: segments.map(({ segment, answers, responses }) => {
          const counts = tally(answers);
          return { ...segment, total: answers.length, counts, mean: null, responses: responses(leadOf(counts)) };
        }),
      };
    }
    if (outcome.kind === "scale") {
      const [min, max] = [outcome.scaleMin!, outcome.scaleMax!];
      const decimals = max - min <= 2 ? 2 : 1;
      const [before, now] = [answersOf(first).map(Number), answersOf(last).map(Number)];
      const [firstMean, mean] = [meanOf(before), meanOf(now)];
      const [responses, baselineResponses] = [last && this.polled(last, clear), this.polled(first, clear)];
      const change = discussed && mean !== null && firstMean !== null ? rounded(mean - firstMean, decimals) : null;
      const place = (state: AgentState) => (clear(state) ? (Number(answerOf(state)) - min) / (max - min) : null);
      return {
        kind: "scale",
        outcomeId,
        prompt,
        responses,
        baselineResponses,
        min,
        max,
        decimals,
        minLabel: outcome.minLabel,
        maxLabel: outcome.maxLabel,
        answered: now.length,
        mean: average(now, decimals),
        exactMean: average(now),
        spread: now.length === 0 ? null : rounded(spreadOf(now)!),
        median: median(now),
        baselineMean: average(before, decimals),
        change,
        changeBeyondNoise: beyondNoise(asked, change, doubtful(responses, baselineResponses), place),
        distribution: Array.from({ length: max - min + 1 }, (_, step) => {
          const value = min + step;
          return { from: value, to: value, count: now.filter((one) => one === value).length };
        }),
        segments: segments.map(({ segment, answers, responses: behind }) => ({
          ...segment, total: answers.length, counts: [], mean: average(answers.map(Number), decimals), responses: behind(),
        })),
      };
    }
    // Only the last poll asks open questions, and in this fake everyone who replies has something to say.
    const poll = last && (discussed || this.run.rounds === 0) ? last : null;
    const answers = poll ? quotesOf(this.posts, known(poll).length).map((quote) => ({ ...quote, postId: null, round: null })) : [];
    const responses = poll && this.polled(poll, () => true);
    const grouped = this.status === "completed" && this.run.analysis && answers.length > 0;
    const unsorted = grouped ? (this.run.unsorted.answers ?? 0) : 0;
    const sorted = answers.length - unsorted;
    const third = Math.floor((sorted * 0.9) / 3);
    return {
      kind: "open",
      outcomeId,
      prompt,
      responses,
      baselineResponses: this.run.rounds === 0 ? responses : null,
      answered: answers.length,
      groups: grouped
        ? [
            { label: "A place to unload before ten", share: shareOf(third * 2, sorted), quotes: answers.slice(0, 3) },
            { label: "A late bus on weekdays", share: shareOf(third, sorted), quotes: answers.slice(3, 6) },
          ]
        : [],
      ungrouped: grouped ? answers.slice(third * 3) : answers,
      unsorted,
    };
  }

  /** The answers of one segment's people, of everyone's in their order. */
  private inSegment(id: string, states: Answer[]): Answer[] {
    return states.filter((_, index) => this.world.agents[index].segmentId === id);
  }

  results(): Results | null {
    const { agents, segments, reactions, points, again } = this.world;
    const { reached, posts } = this;
    if (reached.length === 0) return null;
    const first = reached[0].states;
    const last = reached.at(-1)!;
    const [firstViews, views] = [known(first), known(last.states)];
    const discussed = last !== reached[0];
    const [baseline, latest] = [bandsOf(firstViews), bandsOf(views)];
    const stopped = this.status === "failed" || this.status === "cancelled";
    // Rounds do not ask the outcomes, and first answers are not final where a discussion was to follow.
    const measured = last.stage === "round" || (last.stage === "baseline" && stopped && this.run.rounds > 0) ? null : last.states;
    // Whoever replied in a later round is known by then.
    const moment = (states: Answer[], stage: Stage) => (stage === "round" ? known(states) : states);
    const stanceBehind = (states: Answer[], stage: Stage): Responses => {
      const { support, oppose } = bandsOf(known(states));
      return this.polled(moment(states, stage), ({ stance }) => stance !== null, Math.abs(support.count - oppose.count));
    };
    const moodBehind = (states: Answer[], stage: Stage): Responses => {
      const moods = moodsOf(known(states));
      return this.polled(moment(states, stage), ({ sentiment }) => sentiment !== null, moods ? Math.abs(moods.positive.count - moods.negative.count) : undefined);
    };
    const [responses, baselineResponses] = [stanceBehind(last.states, last.stage), stanceBehind(first, "baseline")];
    const [moodResponses, firstMoodResponses] = [moodBehind(last.states, last.stage), moodBehind(first, "baseline")];
    const doubtful = responses.inDoubt || (discussed && baselineResponses.inDoubt);
    const asked: Asked = { first, again, latest: last.states };
    const supports = ({ stance }: AgentState) => (stance === null ? null : Number(bandOf(stance) === "support"));
    const supportChange = discussed ? changeOf(baseline.support, latest.support) : null;
    const completed = this.status === "completed";
    const analysis = completed && this.run.analysis;
    const sentimentOf = (states: AgentState[]) => average(known(states.map(({ sentiment }) => sentiment)));
    const sentiment = sentimentOf(views);
    const firstSentiment = sentimentOf(firstViews);
    const moods = moodsOf(views);
    const felt = known(views.map(({ emotion }) => emotion));
    const emotionCounts = emotions.map((emotion) => felt.filter((one) => one === emotion).length);

    const voices = agents.map((agent, index) => {
      const own = posts.filter((post) => post.agentId === agent.id);
      const sum = (of: (post: PostView) => number) => own.reduce((total, post) => total + of(post), 0);
      const received = { replies: sum((post) => post.replies), agrees: sum((post) => post.agrees), disagrees: sum((post) => post.disagrees) };
      return {
        agentId: agent.id,
        name: agent.name,
        occupation: agent.occupation,
        segmentId: agent.segmentId,
        score: scoreOf(received),
        ...received,
        stance: last.states[index]?.stance ?? null,
      };
    });
    const allScores = voices.reduce((sum, { score }) => sum + score, 0);
    const topVoices = voices
      .filter(({ score }) => score > 0)
      .sort((a, b) => b.score - a.score || a.name.localeCompare(b.name))
      .slice(0, 8)
      .map((voice) => ({ ...voice, share: rounded(voice.score / allScores) }));
    const writers = new Set(posts.filter(({ themeId }) => themeId !== null).map(({ agentId }) => agentId));
    const inRounds = new Set(posts.filter(({ round }) => round > 0).map(({ agentId }) => agentId));
    const spoke = views.filter(({ agentId }) => inRounds.has(agentId));
    const posters = bandsOf(spoke).support;
    const voiceGap = changeOf(latest.support, posters);
    const rounds = reached
      .filter((point) => point.stage === "round")
      .map(({ round, states }) => {
        const did = (action: Action) => states.filter((state) => state?.action === action).length;
        const active = states.length - did("idle");
        const participants = active - did("pass");
        return {
          round,
          active,
          participants,
          participation: active === 0 ? null : rounded(participants / active),
          posts: did("post"),
          replies: did("reply"),
          agrees: did("agree"),
          disagrees: did("disagree"),
        };
      });
    const themes = themeNames.map(([title, summary], index): ThemeResult => {
      const id = `theme-${index + 1}`;
      const own = posts.filter((post) => post.themeId === id);
      const authors = new Set(own.map((post) => post.agentId));
      const leans = known(views.filter(({ agentId }) => authors.has(agentId)).map(({ stance }) => stance));
      const moodAt = ({ agentId, round }: PostView) => points[round].states[agents.findIndex((agent) => agent.id === agentId)]?.sentiment;
      const theirMoods = known(own.map(moodAt));
      return {
        id,
        title,
        summary,
        authors: shareOf(authors.size, writers.size),
        posts: own.length,
        lean: average(leans),
        leanInDoubt: isMany(authors.size - leans.length, authors.size),
        sentiment: average(theirMoods),
        sentimentInDoubt: isMany(own.length - theirMoods.length, own.length),
        quotes: quotesOf(own, 3),
      };
    }).sort((a, b) => b.authors.count - a.authors.count || b.posts - a.posts || a.title.localeCompare(b.title));
    // A silent run has only its answers in free text, which the final poll asks for.
    const openAnswers = measured !== null && this.world.outcomes.some(({ kind }) => kind === "open");
    const answered = this.run.silent && !openAnswers ? 0 : views.length;
    const results: Results = {
      simulationId: this.id,
      status: this.status,
      finalSource: last.stage === "final" ? "poll" : last.stage === "round" ? "lastRound" : "baseline",
      answered,
      support: {
        latest,
        baseline,
        change: supportChange,
        changeBeyondNoise: beyondNoise(asked, supportChange, doubtful, supports),
        responses,
        baselineResponses,
      },
      opinion: reached.map(({ stage, round, events, states }) => ({
        stage,
        round,
        label: pointLabel(stage, round),
        events,
        bands: bandsOf(known(states)),
        meanSentiment: sentimentOf(known(states)),
        consensus: consensusOf(known(states), stanceBehind(states, stage).inDoubt),
        responses: stanceBehind(states, stage),
        sentimentResponses: moodBehind(states, stage),
      })),
      decisions: this.world.outcomes.map((outcome) => this.decision(outcome, first, measured, discussed)),
      sentiment: {
        mean: sentiment,
        baselineMean: firstSentiment,
        changeBeyondNoise: beyondNoise(
          asked,
          discussed && sentiment !== null && firstSentiment !== null ? sentiment - firstSentiment : null,
          moodResponses.inDoubt || firstMoodResponses.inDoubt,
          (state) => state.sentiment,
        ),
        responses: moodResponses,
        baselineResponses: firstMoodResponses,
        label: sentiment === null ? null : sentimentLabel(sentiment),
        positive: moods && moods.positive,
        neutral: moods && moods.neutral,
        negative: moods && moods.negative,
        baseline: moodsOf(firstViews),
        emotions: emotions.map((emotion, index) => ({ emotion, share: shareOf(emotionCounts[index], felt.length) })),
        emotionResponses: this.polled(moment(last.states, last.stage), ({ emotion }) => emotion !== null, leadOf(emotionCounts)),
      },
      consensus: consensusOf(views, responses.inDoubt),
      polarization: polarizationOf(views, responses.inDoubt),
      mindsChanged: discussed ? mindsChangedOf(first, again, last.states, doubtful) : null,
      themes: {
        items: analysis ? themes : [],
        otherPosts: analysis ? posts.filter((post) => post.themeId === "theme-4").length : null,
        unsortedPosts: analysis ? posts.filter((post) => post.themeId === null).length : 0,
      },
      segments: segments.map(({ id, name }) => {
        const [before, now, twice] = [first, last.states, again].map((states) => this.inSegment(id, states));
        const own = known(now);
        const after = bandsOf(own);
        const change = discussed ? changeOf(bandsOf(known(before)).support, after.support) : null;
        const behind = stanceBehind(now, last.stage);
        const choice = this.world.outcomes.find(({ kind }) => kind === "choice");
        const chosen = known(measured ? own.map(({ answers }) => choice && answers[choice.id]) : []);
        const counts = choice?.options.map((option) => chosen.filter((one) => one === option).length) ?? [];
        const top = leaderOf(counts);
        return {
          id,
          name,
          size: own.length,
          bands: after,
          supportChange: change,
          supportChangeBeyondNoise: beyondNoise({ first: before, again: twice, latest: now }, change, behind.inDoubt || stanceBehind(before, "baseline").inDoubt, supports),
          responses: behind,
          sentiment: sentimentOf(own),
          sentimentResponses: moodBehind(now, last.stage),
          topDecision: choice && top !== null ? { outcomeId: choice.id, option: choice.options[top], share: shareOf(counts[top], chosen.length) } : null,
          countsOnly: own.length < SMALL_SEGMENT,
        };
      }),
      voices: {
        top: topVoices,
        gap: voiceGap === null ? null : { posters, everyone: latest.support, gap: voiceGap, inDoubt: responses.inDoubt || isMany(spoke.length - posters.total, spoke.length) },
      },
      notablePosts: notableOf(posts),
      engagement: {
        posts: posts.filter((post) => post.kind === "post").length,
        replies: posts.filter((post) => post.kind === "reply").length,
        reactions: reactions.filter((reaction) => reaction.round <= this.round).length,
        participation: rounds.length === 0 ? null : rounded(rounds.reduce((sum, one) => sum + one.participants, 0) / rounds.reduce((sum, one) => sum + one.active, 0)),
        rounds,
      },
      reliability: this.reliability(answered, measured),
      report: analysis
        ? {
            headline: "Support grows once people hear about deliveries",
            summary:
              "Most people come to accept the closure. They began with doubts about mornings, when most shops receive their goods. The open question is where vans unload before ten, and nobody has answered it. Those who work late ask for a bus after eleven.",
            findings: [
              {
                title: "Deliveries decide the debate",
                detail: "Shop owners move towards the plan as soon as a loading bay is mentioned.",
                evidence: quotesOf(posts.filter((post) => post.round > 0), 2),
              },
              {
                title: "The side streets worry more people than the main street",
                detail: "Residents next to Harbour Street expect its traffic in front of their doors.",
                evidence: quotesOf(posts.filter((post) => post.round > 1), 1),
              },
            ],
            risks: ["Traffic could move to the side streets."],
            recommendations: ["Name the loading bays before the plan is announced."],
            confidenceNote: "Differences between small segments are not reliable.",
            leftOut: this.run.leftOut,
          }
        : null,
    };
    const answers = known([...reached.filter(({ stage }) => stage !== "round").flatMap(({ states }) => states), ...again]);
    const closed = this.world.outcomes.filter(({ kind }) => kind !== "open").length;
    results.reliability.warnings = warningsOf(results, {
      // Position, mood, emotion, confidence and the closed outcomes.
      points: answers.length * (4 + closed),
      unclear: answers.reduce((sum, state) => sum + state.unclear.length, 0),
      discussion: this.run.rounds > 0,
    });
    return results;
  }

  /** All but the warnings, which follow from the whole result. */
  private reliability(answered: number, poll: Answer[] | null): Results["reliability"] {
    const states = known([...this.reached.flatMap((point) => point.states), ...this.world.again]);
    const usage = this.usage();
    const planned = this.run.people;
    const spread = spreadOf(known(this.reached[0].states.map((state) => state?.stance)));
    // The people write from a short list of sentences, so repeated posts are not counted here.
    const repeatedPosts = 0.04;
    return {
      planned,
      answered,
      coverage: rounded(answered / planned),
      failedCallRate: rounded(usage.failedCalls / usage.steps),
      // The poll that gives the result: the first answers where there is no discussion.
      failedPollRate: poll && (this.points > 1 || this.run.rounds === 0) ? rounded((planned - known(poll).length) / planned) : null,
      meanConfidence: average(known((poll ?? []).map((state) => state?.confidence))),
      confidenceResponses: poll && this.polled(poll, ({ confidence }) => confidence !== null),
      baselineSpread: spread === null ? null : rounded(spread),
      repeatedPosts,
      keptStances: states.filter(({ keptStance }) => keptStance).length,
      unclearAnswers: states.reduce((sum, { unclear }) => sum + unclear.length, 0),
      copiedExamples: 0,
      usage,
      warnings: [],
      issues: [],
      caveat,
    };
  }

  /** With the `run` that it still is, only the points after the first `after`. */
  graph({ run, after }: Routes["simulations/graph"]["request"]): Graph {
    const whole = this.wholeGraph();
    if (run !== whole.run || !after) return whole;
    return { ...whole, agents: [], layout: [], segments: [], follows: [], after, frames: whole.frames.slice(after) };
  }

  private wholeGraph(): Graph {
    const { agents, layout, follows, segments, posts, reactions } = this.world;
    const built = this.points > 0 || (this.status === "running" && this.phase === "baseline");
    // Who does not reply keeps the view they last gave.
    const current = new Map<string, AgentState>();
    return {
      simulationId: this.id,
      agents: built ? agents : [],
      layout: built ? layout : [],
      follows: built ? follows : [],
      segments,
      run: `${this.id}/${this.starts}`,
      after: 0,
      frameCount: this.reached.length,
      frames: this.reached.map(({ stage, round, events, states }): GraphFrame => {
        const said = stage === "round" ? round : -1;
        const replies = posts.filter((post) => post.round === said && post.parent !== null);
        for (const state of known(states)) current.set(state.agentId, state);
        return {
          stage,
          round,
          events,
          label: pointLabel(stage, round),
          bands: bandsOf(known(states)),
          states: known(agents.map(({ id }) => current.get(id))).map(({ agentId, stance, sentiment, emotion, action }) => ({ agentId, stance, sentiment, emotion, action })),
          interactions: [
            ...replies.map((post) => ({ fromId: post.agentId, toId: post.parent!.agentId, kind: "reply" as const, postId: post.parent!.id })),
            ...reactions.filter((one) => one.round === said).map(({ fromId, toId, kind, postId }) => ({ fromId, toId, kind, postId })),
          ],
        };
      }),
    };
  }

  listPosts({ round, agentId, themeId, kind, offset, limit }: Routes["simulations/posts"]["request"]): Routes["simulations/posts"]["response"] {
    const from = offset ?? 0;
    const found = this.posts.filter(
      (post) =>
        (round ?? post.round) === post.round &&
        (agentId ?? post.agentId) === post.agentId &&
        (kind ?? post.kind) === post.kind &&
        (themeId ?? post.themeId) === post.themeId,
    );
    return { posts: found.slice(from, from + (limit ?? 100)), total: found.length };
  }

  agent(agentId: string): AgentDetail {
    const { agents, segments, follows, outcomes } = this.world;
    const index = agents.findIndex((one) => one.id === agentId);
    const agent = agents[index];
    const link = (id: string) => ({ id, name: agents.find((one) => one.id === id)!.name });
    return {
      agent,
      segmentName: segments.find((segment) => segment.id === agent.segmentId)?.name ?? null,
      trajectory: known(this.reached.map(({ states }) => states[index])),
      posts: this.posts.filter((post) => post.agentId === agentId),
      openAnswers:
        this.status === "completed"
          ? outcomes
              .filter((outcome) => outcome.kind === "open")
              .map(({ id, prompt }) => ({ outcomeId: id, prompt, text: "A loading bay that is open before nine." }))
          : [],
      following: follows.filter((follow) => follow.followerId === agentId).map((follow) => link(follow.followeeId)),
      followers: follows.filter((follow) => follow.followeeId === agentId).map((follow) => link(follow.followerId)),
    };
  }
}

const sideOf = (run: Run): Compared => ({ id: run.id, config: run.simulation().config, results: run.results()! });

/** A simulation as the core returns it. */
export const fakeSimulation = (run: FakeRun = { name: "One" }): Simulation => new Run(run, 0, "space-results").simulation();

/** Enough for the table, a comparison, and every way a run can stand. */
export const usualRuns: FakeRun[] = [
  { name: "Close the street all week" },
  { name: "Close the street at weekends", drift: 0.4 },
  { name: "Close it with loading bays", status: "running", reached: 3 },
  { name: "Close it at night", status: "failed", reached: 2 },
  { name: "Close it for one summer", status: "cancelled", reached: 4 },
];

export function fakeResults({ runs = usualRuns, endpoints = 0, onRequest }: ResultsScenario = {}): Transport {
  const core = fakeCore({ otherSpaces: ["space-results"], endpoints });
  const opened = Date.now();
  const space: Space = {
    id: "space-results",
    name: SPACE,
    description: "What happens if Harbour Street closes to cars.",
    simulationCount: runs.length,
    createdAt: now,
    updatedAt: now,
  };
  let ours = runs.map((run, index) => new Run(run, index, space.id));
  const find = (id: string): Run | undefined => ours.find((run) => run.id === id);

  /** Which of these runs a simulation of the shared fake is a copy of. */
  const originals = new Map<string, string>();
  const withOriginal = <One extends Simulation | SimulationSummary>(one: One): One => {
    if (!originals.has(one.id)) return one;
    const from = find(originals.get(one.id)!);
    return { ...one, copiedFrom: from ? { id: from.id, name: from.run.name } : null };
  };

  /** What is asked about one of these simulations, by its id. Everything else goes to the shared fake. */
  const answers: { [R in RouteName]?: (run: Run, body: Routes[R]["request"]) => unknown } = {
    "simulations/get": (run) => run.simulation(),
    "simulations/update": (run, { expectedRevision }) => run.refuse(expectedRevision),
    "simulations/progress": (run) => {
      run.tick();
      return run.state();
    },
    "simulations/results": (run) => run.results(),
    "simulations/graph": (run, body) => run.graph(body),
    "simulations/posts": (run, body) => run.listPosts(body),
    "simulations/agent": (run, { agentId }) => run.agent(agentId),
    "simulations/cancel": (run) => {
      run.status = "cancelled";
      return run.state();
    },
    "simulations/run": (run) => {
      run.start();
      return run.state();
    },
    "simulations/delete": (run) => {
      ours = ours.filter((one) => one !== run);
      return { id: run.id };
    },
    "simulations/export": (run, { format }) => ({
      fileName: `${run.run.name.toLowerCase().replaceAll(" ", "-")}.${format === "json" ? "json" : "md"}`,
      mediaType: format === "json" ? "application/json" : "text/markdown",
      content: `# ${run.run.name}\n`,
    }),
  };
  return async (route, body) => {
    onRequest?.(route as RouteName, body);
    const asked = JSON.parse(body) as { id?: string | null; a?: string; b?: string; name?: string | null; spaceId?: string | null };
    if (route === "simulations/compare") return JSON.stringify(compareRuns(sideOf(find(asked.a!)!), sideOf(find(asked.b!)!)));
    const run = asked.id ? find(asked.id) : undefined;
    const answer = answers[route as RouteName] as ((run: Run, body: unknown) => unknown) | undefined;
    if (run && answer) return JSON.stringify(answer(run, asked));
    // The shared fake makes the copy from its setup, as it does not know the original.
    if (run && route === "simulations/duplicate") {
      const { name, spaceId } = asked;
      const names = [...ours.map((one) => one.run.name), ...(JSON.parse(await core("simulations/list", "{}")) as SimulationSummary[]).map((one) => one.name)];
      const copy = JSON.parse(
        await core("simulations/create", JSON.stringify({ spaceId: spaceId ?? space.id, name: name ?? copyName(run.run.name, names), config: run.simulation().config })),
      ) as Simulation;
      originals.set(copy.id, run.id);
      return JSON.stringify(withOriginal(copy));
    }
    // The core takes the setup of a simulation that is named without one.
    if (run && route === "simulations/estimate") return core(route, JSON.stringify({ config: run.simulation().config, ...asked }));
    const other = await core(route, body);
    if (route === "providers/list") for (const one of ours) one.providerId = (JSON.parse(other) as Provider[])[0]?.id ?? null;
    if (route === "simulations/get" || route === "simulations/update") return JSON.stringify(withOriginal(JSON.parse(other) as Simulation));
    if (route === "spaces/list") return JSON.stringify([space, ...(JSON.parse(other) as Space[])]);
    if (route === "simulations/list") {
      if (Date.now() - opened >= ELSEWHERE_AFTER) for (const one of ours) one.runElsewhere();
      return JSON.stringify([...ours.map((one) => one.summary()), ...(JSON.parse(other) as SimulationSummary[]).map(withOriginal)]);
    }
    return other;
  };
}
