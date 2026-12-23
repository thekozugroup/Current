/**
 * Stands in for the core in tests of the results: everything `fakeCore()` answers, and on top of it a space
 * with simulations that have run, are running, or ended early. The people, their views and their posts come
 * from a seeded generator, and the results are counted from them, so every number on screen agrees with the
 * graph. `.live/results.test.tsx` runs on the real core.
 */
import type { Transport } from "../../src/api/client";
import type {
  Action,
  Agent,
  AgentDetail,
  AgentState,
  Band,
  Bands,
  Comparison,
  ComparisonCaveat,
  Decision,
  Emotion,
  Follow,
  Graph,
  GraphFrame,
  Headline,
  Moods,
  NotablePost,
  NotableReason,
  Outcome,
  Phase,
  PostView,
  Progress,
  Quote,
  Responses,
  ResponsesPair,
  Results,
  Score,
  RouteName,
  Routes,
  RunState,
  Segment,
  Share,
  ShareDelta,
  Simulation,
  SimulationStatus,
  SimulationSummary,
  Space,
  Stage,
  ThemeResult,
  Usage,
  Warning,
} from "../../src/api/types";
import { fakeCore } from "../fake-core";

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
  /** For a run that has not finished: what it is doing. */
  phase?: Phase;
  /** How far people move towards the statement in all, on the scale of a stance. */
  drift?: number;
  /** Whether the model wrote its themes and report. */
  analysis?: boolean;
  /** Set for a run whose people gave no clear answer to anything: every number that needs one is absent. */
  silent?: boolean;
  /** People of a run who answered, but not in a form the engine could read, and who did not reply at all. */
  unclear?: Unclear;
  /** Set for a run stored before the core counted who is missing: the summary behind the table lacks the counts. The results are worked out anew. */
  uncounted?: boolean;
  /** Whether it is the example that was written by hand. */
  sample?: boolean;
  /** How many progress requests a running simulation takes for each step. It stands still without this. */
  pace?: number;
}

/** How many people are missing from a question. The clear answers to the first outcome are then all its first option. */
export interface Unclear {
  /** Never took a clear position on the statement. One more takes theirs in round 2. */
  views?: number;
  /** Of `views`, how many did not reply at all. */
  noReply?: number;
  /** Gave no clear answer to the first outcome. */
  outcome?: number;
}

export interface ResultsScenario {
  runs?: FakeRun[];
  /** Called with the name of every route that is asked for. */
  onRequest?: (route: RouteName) => void;
}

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
const mean = (values: number[]): number =>
  values.length === 0 ? 0 : values.reduce((sum, value) => sum + value, 0) / values.length;

/** A share with its Wilson interval, as the engine reports it. */
function shareOf(count: number, total: number): Share {
  if (total === 0) return { count, total, share: 0, low: 0, high: 0 };
  const share = count / total;
  const square = 1.96 ** 2;
  const middle = (share + square / (2 * total)) / (1 + square / total);
  const half = (1.96 * Math.sqrt((share * (1 - share)) / total + square / (4 * total ** 2))) / (1 + square / total);
  return { count, total, share, low: Math.max(0, middle - half), high: Math.min(1, middle + half) };
}

const bandOf = (stance: number): Band => (stance > 0.2 ? "support" : stance < -0.2 ? "oppose" : "neutral");
const bands: readonly Band[] = ["support", "neutral", "oppose"];
const bandsOf = (all: (number | null)[]): Bands => {
  const stances = all.filter((stance) => stance !== null);
  const count = (band: Band) => shareOf(stances.filter((stance) => bandOf(stance) === band).length, stances.length);
  return { support: count("support"), neutral: count("neutral"), oppose: count("oppose"), meanStance: stances.length === 0 ? null : mean(stances) };
};

const firstNames = ["Ada", "Bram", "Chidi", "Dora", "Emre", "Freya", "Goran", "Hana", "Ivo", "Jonna", "Kofi", "Lena", "Milan", "Nadia", "Oskar", "Petra"];
const lastNames = ["Aalto", "Berg", "Castell", "Dahl", "Eriksen", "Fontaine", "Grieg", "Holt", "Ibsen", "Jansen", "Kovac", "Lind", "Moreau"];
const occupations = ["Baker", "Bus driver", "Teacher", "Shop owner", "Nurse", "Retired engineer", "Courier", "Student", "Architect"];
const segmentNames = [
  "Residents", "Shop owners", "Commuters", "Delivery drivers", "Parents with young children", "Harbour workers",
  "Students", "Older residents", "Restaurant staff", "Cyclists", "Visitors from nearby towns", "Disability advocates",
];
const emotions: Emotion[] = ["enthusiastic", "hopeful", "curious", "neutral", "skeptical", "anxious", "frustrated", "angry"];
const statements: Record<Band, string[]> = {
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

/**
 * Who is behind a share, of everyone who was asked. As in the core, a question is in doubt when a tenth of them are
 * missing, or as many as lie between the two counts that are compared.
 */
function responsesOf(asked: number, clear: number, noReply = 0, gap = Infinity): Responses {
  const missing = asked - clear;
  return { asked, clear, unclear: missing - noReply, noReply, inDoubt: missing > 0 && (missing * 10 >= asked || missing >= gap) };
}
/** How far the first count is ahead of the second. */
function leadOf(counts: number[]): number {
  const [first, second] = [...counts].sort((a, b) => b - a);
  return second === undefined ? Infinity : first - second;
}
/** A quoted text as the core ends a sentence with it: with one mark, the text's own or a full stop. */
const quotedLast = (text: string): string => `\u201c${text}\u201d${/[?!.]$/.test(text) ? "" : "."}`;

/** The core's words for every question of the last poll whose missing people could change its reading. */
function missingAnswers({ support, decisions }: Pick<Results, "support" | "decisions">): Warning[] {
  const warning = (message: string, outcomeId: string | null): Warning => ({ kind: "missingAnswers", message, outcomeId });
  const some = ({ asked, clear }: Responses, about: string, kept: string): string =>
    `${asked - clear} of ${asked} people gave no clear answer ${about} They are left out of the ${kept}.`;
  const shares = "shares, so the real split may differ";
  const found: Warning[] = [];
  if (support.responses.inDoubt) {
    const message =
      support.responses.clear === 0
        ? "Nobody gave a clear answer on whether they support the statement, so there is no result for it."
        : some(support.responses, "on whether they support the statement.", shares);
    found.push(warning(message, null));
  }
  for (const { kind, prompt, outcomeId, responses } of decisions) {
    if (!responses?.inDoubt) continue;
    const message =
      responses.clear === 0
        ? `Nobody gave a clear answer to this question, so it has no result: ${quotedLast(prompt)}`
        : some(responses, `to ${quotedLast(prompt)}`, kind === "scale" ? "mean, so the real one may differ" : shares);
    found.push(warning(message, outcomeId));
  }
  return found;
}

/** People by how they feel, with the limits of the core's label. */
function moodsOf(states: AgentState[]): Moods | null {
  const felt = states.map(({ sentiment }) => sentiment).filter((sentiment) => sentiment !== null);
  if (felt.length === 0) return null;
  const share = (is: (sentiment: number) => boolean) => shareOf(felt.filter(is).length, felt.length);
  return { positive: share((one) => one >= 0.2), neutral: share((one) => Math.abs(one) < 0.2), negative: share((one) => one <= -0.2) };
}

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

/** The whole run, of which a simulation shows what it has reached. */
interface World {
  agents: Agent[];
  segments: Segment[];
  layout: Graph["layout"];
  follows: Follow[];
  /** The first answers, each round, and the final poll when there was a discussion. */
  points: { stage: Stage; round: number; events: string[]; states: AgentState[] }[];
  posts: PostView[];
  reactions: { fromId: string; toId: string; kind: "agree" | "disagree"; postId: string; round: number }[];
  outcomes: Outcome[];
}

function buildWorld(id: string, run: Required<FakeRun>, seed: number): World {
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

  const { views = 0, outcome: unread = 0 } = run.unclear;
  // Those without a clear view are the first people, so that they also write and are written to.
  const hasView = (index: number, stage: Stage, round: number): boolean =>
    index >= views && !(views > 0 && index === views && views < run.people && (stage === "baseline" || round < 2));
  const outcomes = outcomeList.slice(0, run.outcomes);
  const start = agents.map((_, index) => clamp(next() * 1.9 - 0.95 + (((index % groups) % 3) - 1) * 0.12));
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
    return {
      agentId: agents[index].id,
      stage,
      round,
      stance: hasView(index, stage, round) ? stance : null,
      sentiment: clamp(stance * 0.7),
      emotion: emotions[Math.min(7, Math.floor(((1 - stance) / 2) * 8))],
      confidence: 0.5 + next() * 0.4,
      action,
      answers: stage === "round" ? {} : answersFor(index, stance),
      reason: pick(statements[bandOf(stance)]),
      keptStance: false,
      unclear: [],
      copiedExample: false,
    };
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
      themeId: run.analysis ? `theme-${(posts.length % 4) + 1}` : null,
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

  const first = agents.map((_, index) => stateAt(index, "baseline", 0, "post"));
  const points: World["points"] = [{ stage: "baseline", round: 0, events: [], states: first }];
  first.forEach((state, index) => write(index, 0, state.stance, null));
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
  if (run.rounds > 0) {
    const states = agents.map((_, index) => stateAt(index, "final", run.rounds, "idle"));
    points.push({ stage: "final", round: run.rounds, events: [], states });
  }
  return { agents, segments, layout, follows, points, posts, reactions, outcomes };
}

const usageAfter = (calls: number): Usage => ({
  calls,
  steps: calls,
  failedCalls: 0,
  promptTokens: calls * 730,
  completionTokens: calls * 112,
  durationMs: calls * 540,
});
const stancesOf = (states: AgentState[]): (number | null)[] => states.map((state) => state.stance);
const quotesOf = (posts: PostView[], count: number): Quote[] =>
  posts
    .slice(0, count)
    .map(({ agentId, agentName, content, id, round, stance }) => ({ agentId, agentName, text: content, postId: id, round, stance }));

const noScore: Score = { score: null, label: "No clear answers", note: null };

/** The same results had nobody given a clear answer: what the core reports as `null`, and shares of nobody. */
function withoutAnswers(results: Results): Results {
  const none = bandsOf([]);
  const nobody = shareOf(0, 0);
  const { planned } = results.reliability;
  const allMissing = responsesOf(planned, 0, planned);
  const support = { latest: none, baseline: none, change: null, responses: allMissing, baselineResponses: allMissing };
  const decisions = results.decisions.map((decision): Decision => {
    // A poll that did not take place has nobody missing.
    const polled = decision.responses !== null;
    const missing = { responses: polled ? allMissing : null, baselineResponses: allMissing };
    if (decision.kind === "choice") {
      const options = decision.options.map(({ option }) => ({ option, baseline: nobody, latest: polled ? nobody : null, change: null }));
      return { ...decision, ...missing, options, top: null, segments: [] };
    }
    if (decision.kind === "open") return { ...decision, responses: missing.responses, answered: 0, groups: [], ungrouped: [] };
    const distribution = decision.distribution.map((bin) => ({ ...bin, count: 0 }));
    return { ...decision, ...missing, answered: 0, mean: null, median: null, baselineMean: null, change: null, distribution, segments: [] };
  });
  return {
    ...results,
    answered: 0,
    support,
    decisions,
    opinion: results.opinion.map((point) => ({ ...point, bands: none, meanSentiment: null, consensus: noScore })),
    sentiment: { mean: null, baselineMean: null, label: null, positive: null, neutral: null, negative: null, baseline: null, emotions: results.sentiment.emotions.map((one) => ({ ...one, share: nobody })) },
    consensus: noScore,
    polarization: noScore,
    mindsChanged: null,
    themes: { ...results.themes, items: results.themes.items.map((theme) => ({ ...theme, lean: null, sentiment: null })) },
    segments: results.segments.map((segment) => ({ ...segment, bands: none, supportChange: null, sentiment: null, countsOnly: true })),
    reliability: {
      ...results.reliability,
      answered: 0,
      coverage: 0,
      failedCallRate: 0.6,
      failedPollRate: 1,
      meanConfidence: null,
      baselineSpread: null,
      warnings: [
        ...results.reliability.warnings.filter(({ kind }) => kind === "incomplete"),
        ...missingAnswers({ support, decisions }),
        { kind: "lowCoverage", message: `None of the ${planned} people gave a clear answer, so there are no final numbers.`, outcomeId: null },
        { kind: "failedCalls", message: "60% of steps got no usable reply from the model, and 100% in the final poll. A larger model or lower concurrency may help.", outcomeId: null },
        ...results.reliability.warnings.filter(({ kind }) => kind !== "incomplete"),
      ],
    },
  };
}

const isNobody = (all: Bands): boolean => all.support.total === 0;

/** One simulation with everything it has reached. */
class Run {
  readonly id: string;
  readonly run: Required<FakeRun>;
  readonly world: World;
  status: SimulationStatus;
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
      analysis: true,
      pace: 0,
      silent: false,
      sample: false,
      unclear: {},
      uncounted: false,
      ...run,
    };
    this.world = buildWorld(this.id, this.run, 40 + index);
    this.status = this.run.status;
    this.phase = this.status === "draft" ? "idle" : this.status === "completed" ? "done" : this.run.phase;
    this.points = this.status === "completed" ? this.world.points.length : this.status === "draft" ? 0 : this.run.reached + 1;
  }

  private get reached(): World["points"] {
    return this.world.points.slice(0, this.points);
  }
  private get round(): number {
    return this.reached.at(-1)?.round ?? 0;
  }
  private get posts(): PostView[] {
    return this.points === 0 ? [] : this.world.posts.filter((post) => post.round <= this.round);
  }

  start(): void {
    this.status = "running";
    this.phase = "preparing";
    this.points = 0;
    this.asked = 0;
  }

  /** Lets time pass for a run that moves. */
  tick(): void {
    if (this.status !== "running" || this.run.pace === 0 || ++this.asked % this.run.pace !== 0) return;
    if (this.points < this.world.points.length) {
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
    // The engine's own words. They hold no counts of people, which are in the steps.
    const messages: Partial<Record<Phase, string>> = {
      preparing: "Preparing the scenario",
      population: "Writing personas",
      baseline: "Collecting first reactions",
      rounds: `Round ${Math.min(rounds, this.round + 1)} of ${rounds}`,
      final: "Taking the final poll",
      report: "Writing the report",
      done: "Done",
    };
    const stepDone = this.phase === "baseline" && this.points === 0 ? 9 : this.phase === "baseline" || this.phase === "final" ? people : 0;
    const part = 0.08 + (0.85 * this.points) / (this.world.points.length + 1);
    return {
      phase: this.phase,
      // The rounds behind it. The message names the one under way.
      round: this.round,
      totalRounds: rounds,
      stepDone,
      stepTotal: people,
      fraction: this.status === "completed" ? 1 : this.phase === "preparing" ? 0.02 : part,
      message: messages[this.phase] ?? "",
    };
  }

  private headline(): Headline | null {
    const results = this.results();
    if (!results) return null;
    const { support, sentiment, decisions, report } = results;
    const counted = !this.run.uncounted;
    const decision = decisions.find((one) => one.kind === "choice");
    const top = decision?.kind === "choice" ? decision.options.find(({ option }) => option === decision.top) : undefined;
    return {
      support: support.latest.support,
      supportResponses: counted ? support.responses : null,
      supportChange: support.change,
      sentiment: sentiment.mean,
      sentimentLabel: sentiment.label,
      topDecision: decision && top?.latest ? { outcomeId: decision.outcomeId, option: top.option, share: top.latest } : null,
      topDecisionResponses: counted && top?.latest && decision ? decision.responses : null,
      text: report?.headline ?? null,
    };
  }

  private usage(): Usage {
    return usageAfter(this.points * this.run.people);
  }

  state(): RunState {
    return {
      id: this.id,
      status: this.status,
      revision: 1,
      progress: this.progress(),
      usage: this.usage(),
      headline: this.headline(),
      error:
        this.status === "failed"
          ? "The endpoint stopped answering after 5 tries. Check that it is running, then run the simulation again."
          : null,
      remoteText: this.status === "failed" ? "upstream connect error: connection refused (model gpt-5-mini, attempt 5)" : null,
    };
  }

  simulation(): Simulation {
    const { name, people, rounds } = this.run;
    const draft = this.status === "draft";
    return {
      ...this.state(),
      revision: 1,
      spaceId: this.spaceId,
      name,
      config: {
        question: "How would people around the harbour react if the main street closed to cars?",
        proposition,
        context:
          "Harbour Street carries 9,000 vehicles a day. A tram line runs two streets away, and 46 shops depend on morning deliveries.",
        factors: [
          { id: "factor-1", name: "Closure", value: "Every day from 10 to 22", note: null },
          { id: "factor-2", name: "Buses", value: "Free after 18", note: "On two lines" },
        ],
        population: { size: people, segments: this.world.segments },
        outcomes: this.world.outcomes,
        rounds,
        events: rounds >= 3 ? [{ id: "event-1", round: 3, content: news }] : [],
        providerId: null,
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

  private decision(outcome: Outcome, first: AgentState[], last: AgentState[] | null): Decision {
    const { id: outcomeId, prompt } = outcome;
    const answersOf = (states: AgentState[]) => states.map((state) => state.answers[outcomeId]);
    const compared = last !== null && last !== first;
    const known = (states: AgentState[]) => states.filter((state) => state.answers[outcomeId] !== undefined).length;
    const lead = (states: AgentState[]) =>
      outcome.kind === "choice" ? leadOf(outcome.options.map((option) => answersOf(states).filter((one) => one === option).length)) : Infinity;
    const behind = (states: AgentState[] | null) => (states ? responsesOf(states.length, known(states), 0, lead(states)) : null);
    const responses = behind(last);
    const baselineResponses = behind(first);
    const bySegment = (answer: (states: AgentState[]) => { counts: number[]; mean: number | null }) =>
      this.world.segments.map((segment) => {
        const states = (last ?? first).filter((state) => this.segmentOf(state.agentId) === segment.id);
        return { segmentId: segment.id, segmentName: segment.name, total: known(states), ...answer(states) };
      });
    if (outcome.kind === "choice") {
      const count = (states: AgentState[], option: string) => answersOf(states).filter((one) => one === option).length;
      const options = outcome.options.map((option) => {
        const baseline = shareOf(count(first, option), known(first));
        const latest = last && shareOf(count(last, option), known(last));
        return { option, baseline, latest, change: latest && compared ? latest.share - baseline.share : null };
      });
      return {
        kind: "choice",
        outcomeId,
        prompt,
        responses,
        baselineResponses,
        options,
        top: last && [...options].sort((a, b) => b.latest!.count - a.latest!.count)[0].option,
        segments: bySegment((states) => ({ counts: outcome.options.map((option) => count(states, option)), mean: null })),
      };
    }
    if (outcome.kind === "scale") {
      const [min, max] = [outcome.scaleMin!, outcome.scaleMax!];
      const values = (states: AgentState[]) => answersOf(states).map(Number).sort((a, b) => a - b);
      const final = last ? values(last) : [];
      const baselineMean = mean(values(first));
      return {
        kind: "scale",
        outcomeId,
        prompt,
        responses,
        baselineResponses,
        min,
        max,
        minLabel: outcome.minLabel,
        maxLabel: outcome.maxLabel,
        answered: final.length,
        mean: last && mean(final),
        median: last && final[Math.floor(final.length / 2)],
        baselineMean,
        change: compared ? mean(final) - baselineMean : null,
        distribution: Array.from({ length: max - min + 1 }, (_, step) => {
          const value = min + step;
          return { from: value, to: value, count: final.filter((one) => one === value).length };
        }),
        segments: bySegment((states) => ({ counts: [], mean: mean(values(states)) })),
      };
    }
    const answers = last ? quotesOf(this.posts, last.length).map((quote) => ({ ...quote, postId: null, round: null })) : [];
    const grouped = this.run.analysis && answers.length > 0;
    const third = Math.floor(answers.length / 3);
    return {
      kind: "open",
      outcomeId,
      prompt,
      // Only the last poll asks open questions, and in this fake everyone has something to say.
      responses: last ? responsesOf(last.length, last.length) : null,
      baselineResponses: null,
      answered: answers.length,
      groups: grouped
        ? [
            { label: "A place to unload before ten", share: shareOf(third * 2, answers.length), quotes: answers.slice(0, 3) },
            { label: "A late bus on weekdays", share: shareOf(third, answers.length), quotes: answers.slice(3, 6) },
          ]
        : [],
      ungrouped: grouped ? answers.slice(third * 3) : answers,
    };
  }

  private segmentOf(agentId: string): string | null {
    return this.world.agents.find((agent) => agent.id === agentId)?.segmentId ?? null;
  }

  results(): Results | null {
    const results = this.counted();
    return results && this.run.silent ? withoutAnswers(results) : results;
  }

  private counted(): Results | null {
    const { agents, segments, points: all, reactions } = this.world;
    const { reached, posts } = this;
    if (reached.length === 0) return null;
    const first = reached[0].states;
    const last = reached.at(-1)!;
    const [baseline, latest] = [bandsOf(stancesOf(first)), bandsOf(stancesOf(last.states))];
    const change = reached.length > 1 && !isNobody(latest) && !isNobody(baseline) ? latest.support.share - baseline.support.share : null;
    const final = last.stage === "final" || all.length === 1 ? last.states : null;
    const both = first.flatMap((state, index) => {
      const to = last.states[index].stance;
      return state.stance === null || to === null ? [] : [{ from: bandOf(state.stance), to: bandOf(to) }];
    });
    const moved = both.filter(({ from, to }) => from !== to).length;
    const noise = shareOf(Math.round(both.length * 0.1), both.length);
    const detectable = moved / both.length > noise.high;
    const noReply = this.run.unclear.noReply ?? 0;
    const behind = (states: AgentState[]) => {
      const { support, oppose } = bandsOf(stancesOf(states));
      return responsesOf(states.length, support.total, noReply, Math.abs(support.count - oppose.count));
    };
    const completed = this.status === "completed";
    const analysis = completed && this.run.analysis;
    const sentiment = mean(last.states.map((state) => state.sentiment ?? 0));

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
        stance: last.states[index].stance,
      };
    });
    const allScores = voices.reduce((sum, { score }) => sum + score, 0);
    const topVoices = voices
      .filter(({ score }) => score > 0)
      .sort((a, b) => b.score - a.score || a.name.localeCompare(b.name))
      .slice(0, 8)
      .map((voice) => ({ ...voice, share: voice.score / allScores }));
    // The people come a little closer to each other at every point.
    const consensusAt = (index: number): Score => {
      if (isNobody(bandsOf(stancesOf(reached[index].states)))) return noScore;
      const score = 0.41 - 0.02 * (reached.length - 1 - index);
      return { score, label: score < 0.4 ? "Divided" : "Mixed views", note: null };
    };
    const moods = moodsOf(last.states);
    const rounds = reached
      .filter((point) => point.stage === "round")
      .map(({ round, states }) => {
        const did = (action: Action) => states.filter((state) => state.action === action).length;
        const active = states.length - did("idle");
        const participants = active - did("pass");
        return {
          round,
          active,
          participants,
          participation: participants / active,
          posts: did("post"),
          replies: did("reply"),
          agrees: did("agree"),
          disagrees: did("disagree"),
        };
      });
    const themes = themeNames.map(([title, summary], index): ThemeResult => {
      const id = `theme-${index + 1}`;
      const own = posts.filter((post) => post.themeId === id);
      const stances = own.map((post) => post.stance).filter((stance) => stance !== null);
      const lean = stances.length === 0 ? null : mean(stances);
      const authors = shareOf(new Set(own.map((post) => post.agentId)).size, agents.length);
      return { id, title, summary, authors, posts: own.length, lean, sentiment: lean && lean * 0.7, quotes: quotesOf(own, 3) };
    }).sort((a, b) => b.authors.count - a.authors.count);
    const warnings: Results["reliability"]["warnings"] = [];
    if (this.status === "failed" || this.status === "cancelled") {
      const message = "The run ended without a final poll, so these are the last views collected. Questions that only the final poll asks have no final result.";
      warnings.push({ kind: "incomplete", message, outcomeId: null });
    }
    const decisions = this.world.outcomes.map((outcome) => this.decision(outcome, first, final));
    const support = { latest, baseline, change, responses: behind(last.states), baselineResponses: behind(first) };
    if (!this.run.silent) warnings.push(...missingAnswers({ support, decisions }));
    if (completed && !analysis) {
      warnings.push({ kind: "missingAnalysis", message: "The model could not produce themes or the written report. The numbers are not affected.", outcomeId: null });
    }
    return {
      simulationId: this.id,
      status: this.status,
      finalSource: final && all.length > 1 ? "poll" : last.stage === "round" ? "lastRound" : "baseline",
      answered: agents.length,
      support,
      opinion: reached.map(({ stage, round, events, states }, index) => ({
        stage,
        round,
        label: stage,
        events,
        bands: bandsOf(stancesOf(states)),
        meanSentiment: mean(states.map((state) => state.sentiment ?? 0)),
        consensus: consensusAt(index),
      })),
      decisions,
      sentiment: {
        mean: sentiment,
        baselineMean: mean(first.map((state) => state.sentiment ?? 0)),
        label: sentiment >= 0.2 ? "Positive" : sentiment <= -0.2 ? "Negative" : "Mixed",
        positive: moods && moods.positive,
        neutral: moods && moods.neutral,
        negative: moods && moods.negative,
        baseline: moodsOf(first),
        emotions: emotions.map((emotion) => ({
          emotion,
          share: shareOf(last.states.filter((state) => state.emotion === emotion).length, agents.length),
        })),
      },
      consensus: consensusAt(reached.length - 1),
      polarization: isNobody(latest) ? noScore : { score: 0.58, label: "High", note: null },
      mindsChanged:
        reached.length < 2 || both.length === 0
          ? null
          : {
              changed: shareOf(moved, both.length),
              noise,
              detectable,
              flows: bands.flatMap((from) =>
                bands.map((to) => ({
                  from,
                  to,
                  count: both.filter((one) => one.from === from && one.to === to).length,
                })),
              ),
              note: detectable
                ? "More people changed than changed when asked twice."
                : "This is within what changes when people are asked twice.",
            },
      themes: {
        items: analysis ? themes : [],
        otherPosts: analysis ? posts.filter((post) => post.themeId === "theme-4").length : posts.length,
      },
      segments: segments.map(({ id, name }) => {
        const own = (states: AgentState[]) => bandsOf(stancesOf(states.filter((state) => this.segmentOf(state.agentId) === id)));
        const [before, after] = [own(first), own(last.states)];
        const size = agents.filter((agent) => agent.segmentId === id).length;
        return {
          id,
          name,
          size,
          bands: after,
          supportChange: change === null || isNobody(before) || isNobody(after) ? null : after.support.share - before.support.share,
          sentiment: after.meanStance === null ? null : after.meanStance * 0.7,
          topDecision: null,
          countsOnly: after.support.total < 5,
        };
      }),
      voices: { top: topVoices, gap: null },
      notablePosts: notableOf(posts),
      engagement: {
        posts: posts.filter((post) => post.kind === "post").length,
        replies: posts.filter((post) => post.kind === "reply").length,
        reactions: reactions.filter((reaction) => reaction.round <= this.round).length,
        participation: rounds.length === 0 ? null : mean(rounds.map((round) => round.participation)),
        rounds,
      },
      reliability: {
        planned: agents.length,
        answered: agents.length,
        coverage: 1,
        failedCallRate: 0,
        failedPollRate: final ? 0 : null,
        meanConfidence: 0.68,
        baselineSpread: isNobody(baseline) ? null : 0.5,
        repeatedPosts: 0.04,
        keptStances: 2,
        unclearAnswers: 0,
        copiedExamples: 0,
        usage: this.usage(),
        warnings,
        issues: [],
        caveat:
          "These are answers of a language model playing people. They show how arguments could spread, not what a real population will do.",
      },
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
          }
        : null,
    };
  }

  graph(): Graph {
    const { agents, layout, follows, segments, posts, reactions } = this.world;
    const built = this.points > 0 || (this.status === "running" && this.phase === "baseline");
    return {
      simulationId: this.id,
      agents: built ? agents : [],
      layout: built ? layout : [],
      follows: built ? follows : [],
      segments,
      frames: this.reached.map(({ stage, round, events, states }): GraphFrame => {
        const said = stage === "round" ? round : -1;
        const replies = posts.filter((post) => post.round === said && post.parent !== null);
        return {
          stage,
          round,
          events,
          label: stage,
          bands: bandsOf(stancesOf(states)),
          states: states.map(({ agentId, stance, sentiment, emotion, action }) => ({ agentId, stance, sentiment, emotion, action })),
          interactions: [
            ...replies.map((post) => ({ fromId: post.agentId, toId: post.parent!.agentId, kind: "reply" as const, postId: post.id })),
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
      trajectory: this.reached.map(({ states }) => states[index]),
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

const inDoubt = ({ a, b }: ResponsesPair): boolean => !!a?.inDoubt || !!b?.inDoubt;

function difference(a: Share, b: Share, behind: ResponsesPair): ShareDelta {
  if (a.total === 0 || b.total === 0) return { a, b, delta: null, low: null, high: null, clear: false };
  const delta = b.share - a.share;
  const low = delta - Math.hypot(b.share - b.low, a.high - a.share);
  const high = delta + Math.hypot(b.high - b.share, a.share - a.low);
  return { a, b, delta, low, high, clear: !inDoubt(behind) && (low > 0 || high < 0) };
}

const measured: Record<Results["finalSource"], string> = {
  poll: "its final poll",
  lastRound: "the last round of discussion",
  baseline: "the first answers",
};

/** The core's words about a comparison of two setups with one factor that differs. */
function noteOf(
  first: Results,
  second: Results,
  { support, supportResponses, decisions, otherDifferences }: Pick<Comparison, "support" | "supportResponses" | "decisions" | "otherDifferences">,
): string {
  const sameSource = first.finalSource === second.finalSource;
  const opening = (): string => {
    if (otherDifferences.length > 0) return "The setups differ in more than their factors, so the difference cannot be put down to the factors alone.";
    if (!sameSource) return "One factor differs, but the two sides were measured at different points, so the difference cannot be put down to it.";
    if (support.delta === null) {
      const where = support.a.total === 0 && support.b.total === 0 ? "either side" : "one side";
      return `One factor differs, but no one took a clear position on ${where}, so support cannot be compared.`;
    }
    if (inDoubt(supportResponses)) return "One factor differs, but the difference in support cannot be called clear.";
    return support.clear
      ? "One factor differs, and the difference in support is larger than chance alone would explain."
      : "One factor differs, and the difference in support is small enough to be chance.";
  };
  const note = [opening()];
  if (!sameSource) {
    note.push(`The first run\u2019s numbers come from ${measured[first.finalSource]}, the second run\u2019s from ${measured[second.finalSource]}.`);
  } else if (first.finalSource !== "poll") {
    note.push(`Both runs\u2019 numbers come from ${measured[first.finalSource]}.`);
  }
  const doubted = decisions
    .filter(({ options, responses }) => inDoubt(responses) && options.some(({ change }) => change.delta !== null))
    .map(({ prompt }) => prompt);
  const places = [
    ...(support.delta !== null && inDoubt(supportResponses) ? ["in support"] : []),
    ...(doubted.length > 0
      ? [`in the answers to ${[...doubted.slice(0, -1).map((prompt) => `\u201c${prompt}\u201d`), quotedLast(doubted.at(-1)!)].join(" and ")}`]
      : []),
  ];
  if (places.length > 0) note.push(`People without a clear answer could explain the difference ${places.join(" and ")}${doubted.length > 0 ? "" : "."}`);
  const finished = [first, second].map(({ status }) => status === "completed");
  if (!finished[0] && !finished[1]) note.push("Neither run was completed.");
  else if (!finished[0] || !finished[1]) note.push(`The ${finished[0] ? "second" : "first"} run was not completed.`);
  return note.join(" ");
}

function compare(a: Run, b: Run): Comparison {
  const [first, second] = [a.results()!, b.results()!];
  const supportResponses = { a: first.support.responses, b: second.support.responses };
  const support = difference(first.support.latest.support, second.support.latest.support, supportResponses);
  const partial = a.status !== "completed" || b.status !== "completed";
  const caveatOf = (responses: ResponsesPair): ComparisonCaveat | null => (inDoubt(responses) ? "missingAnswers" : partial ? "partialRun" : null);
  const decisions = first.decisions.flatMap((decision, index) => {
    const other = second.decisions[index];
    if (decision.kind !== "choice" || other?.kind !== "choice") return [];
    const responses = { a: decision.responses, b: other.responses };
    const options = decision.options.map(({ option, latest }, at) => ({
      option,
      change: difference(latest!, other.options[at].latest!, responses),
    }));
    return [{ prompt: decision.prompt, options, responses, caveat: caveatOf(responses) }];
  });
  const otherDifferences = a.run.people === b.run.people ? [] : ["Number of people"];
  return {
    a: a.id,
    b: b.id,
    factors: [{ name: "Closure", a: "Every day from 10 to 22", b: "Weekends only" }],
    otherDifferences,
    seeds: { a: 1, b: 2 },
    support,
    supportResponses,
    caveat: caveatOf(supportResponses),
    decisions,
    note: noteOf(first, second, { support, supportResponses, decisions, otherDifferences }),
  };
}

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

export function fakeResults({ runs = usualRuns, onRequest }: ResultsScenario = {}): Transport {
  const core = fakeCore();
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

  /** What is asked about one of these simulations, by its id. Everything else goes to the shared fake. */
  const answers: { [R in RouteName]?: (run: Run, body: Routes[R]["request"]) => unknown } = {
    "simulations/get": (run) => run.simulation(),
    "simulations/progress": (run) => {
      run.tick();
      return run.state();
    },
    "simulations/results": (run) => run.results(),
    "simulations/graph": (run) => run.graph(),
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
    onRequest?.(route as RouteName);
    const asked = JSON.parse(body) as { id?: string | null; a?: string; b?: string };
    if (route === "simulations/compare") return JSON.stringify(compare(find(asked.a!)!, find(asked.b!)!));
    const run = asked.id ? find(asked.id) : undefined;
    const answer = answers[route as RouteName] as ((run: Run, body: unknown) => unknown) | undefined;
    if (run && answer) return JSON.stringify(answer(run, asked));
    const other = await core(route, body);
    if (route === "spaces/list") return JSON.stringify([space, ...(JSON.parse(other) as Space[])]);
    if (route === "simulations/list") {
      return JSON.stringify([...ours.map((one) => one.summary()), ...(JSON.parse(other) as SimulationSummary[])]);
    }
    return other;
  };
}
