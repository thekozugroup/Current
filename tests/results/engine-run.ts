/**
 * What the engine makes of a run: its results from what everyone answered and wrote, as `compute` in
 * `crates/current-core/src/metrics/mod.rs`. The fake results are made here, and `engine-run.test.ts` compares it with
 * the engine's own results.
 */
import type {
  Action,
  Agent,
  AgentState,
  Decision,
  Emotion,
  Headline,
  Issue,
  NotablePost,
  NotableReason,
  Outcome,
  Quote,
  Report,
  Responses,
  Results,
  SegmentResult,
  SimulationConfig,
  SimulationStatus,
  Stage,
  Support,
  ThemeResult,
  Usage,
} from "../../src/api/types";
import {
  average,
  bandOf,
  bandsOf,
  beyondNoise,
  changeOf,
  consensusOf,
  histogramOf,
  isMany,
  known,
  leaderOf,
  leadOf,
  meanOf,
  median,
  mindsChangedOf,
  moodsOf,
  polarizationOf,
  ratio,
  repeatedShare,
  responsesOf,
  round as rounded,
  sentimentLabel,
  shareOf,
  spreadOf,
  warningsOf,
  type Answer,
  type Answers,
  rangeOf,
} from "./engine-rules";
import { RESPONSE_WEIGHTS, SMALL_SEGMENT } from "../../src/viz/limits";
import { caveat } from "./engine-sentences";

/** One time at which everyone was asked, or a round. The answers are in the order of the people. */
export interface Moment {
  stage: Stage;
  round: number;
  events: string[];
  states: Answers;
}

export interface RecordedPost {
  id: string;
  agentId: string;
  round: number;
  /** The post it replies to. */
  parentId: string | null;
  content: string;
  /** Null for one that fits no theme, and for one that was not sorted. */
  themeId: string | null;
  unsorted: boolean;
}

export interface RecordedReaction {
  agentId: string;
  postId: string;
  kind: "agree" | "disagree";
}

/** An answer to an open question. */
export interface OpenAnswer {
  outcomeId: string;
  agentId: string;
  text: string;
  group: string | null;
  unsorted: boolean;
}

/** All that is stored of a run. */
export interface Recorded {
  id: string;
  status: SimulationStatus;
  config: Pick<SimulationConfig, "population" | "outcomes" | "rounds">;
  agents: readonly Agent[];
  /** The first answers, the rounds, and the final poll where it was begun. */
  moments: readonly Moment[];
  /** The first answers once more. */
  again: Answers;
  /** In the order they were written. */
  posts: readonly RecordedPost[];
  reactions: readonly RecordedReaction[];
  themes: readonly { id: string; title: string; summary: string }[];
  openAnswers: readonly OpenAnswer[];
  usage: Usage;
  issues: Issue[];
  report: Report | null;
}

export const emotions: Emotion[] = ["enthusiastic", "hopeful", "curious", "neutral", "skeptical", "anxious", "frustrated", "angry"];

const momentNames: Record<Stage, (round: number) => string> = {
  baseline: () => "Start",
  stability: () => "Start",
  round: (round) => `Round ${round}`,
  final: () => "Final poll",
};
/** What a moment is called in the data. */
export const pointLabel = (stage: Stage, round: number): string => momentNames[stage](round);

const TOP_VOICES = 8;
const NOTABLE_POSTS = 5;
const QUOTES = 3;

/* What the posts drew */

interface Received {
  replies: number;
  agrees: number;
  disagrees: number;
}
const scoreOf = ({ replies, agrees, disagrees }: Received): number => replies * RESPONSE_WEIGHTS.reply + agrees * RESPONSE_WEIGHTS.agree + disagrees * RESPONSE_WEIGHTS.disagree;

/** What each post drew from others than its author. A post that drew nothing is not in it. */
function receivedBy(posts: readonly RecordedPost[], reactions: readonly RecordedReaction[]): Map<string, Received> {
  const authors = new Map(posts.map(({ id, agentId }) => [id, agentId]));
  const found = new Map<string, Received>();
  const add = (postId: string, by: string, what: keyof Received) => {
    if (!authors.has(postId) || authors.get(postId) === by) return;
    const now = found.get(postId) ?? { replies: 0, agrees: 0, disagrees: 0 };
    found.set(postId, { ...now, [what]: now[what] + 1 });
  };
  for (const { parentId, agentId } of posts) if (parentId !== null) add(parentId, agentId, "replies");
  for (const { postId, agentId, kind } of reactions) add(postId, agentId, kind === "agree" ? "agrees" : "disagrees");
  return found;
}

/** The posts with the most of each kind, each once, and then those with the highest score. */
function notableOf(posts: readonly RecordedPost[], received: Map<string, Received>): { post: RecordedPost; reason: NotableReason }[] {
  const left = posts
    .filter(({ id }) => received.has(id))
    .map((post, at) => ({ post, at, got: received.get(post.id)! }))
    .sort((a, b) => scoreOf(b.got) - scoreOf(a.got) || a.at - b.at);
  const all = [...left];
  const found: { post: RecordedPost; reason: NotableReason }[] = [];
  const reasons: [NotableReason, keyof Received][] = [["mostReplies", "replies"], ["mostAgreement", "agrees"], ["mostDisagreement", "disagrees"]];
  for (const [reason, what] of reasons) {
    const most = Math.max(0, ...all.map(({ got }) => got[what]));
    const at = left.findIndex(({ got }) => most > 0 && got[what] === most);
    if (at >= 0) found.push({ post: left.splice(at, 1)[0].post, reason });
  }
  return [...found, ...left.map(({ post }) => ({ post, reason: "nextByScore" as const }))].slice(0, NOTABLE_POSTS);
}

/** By the bytes of a text, as the engine orders names. */
const compareText = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
const bytesOf = (text: string): number => encodeURIComponent(text).replace(/%../g, "-").length;

/* Who said what */

/** Lookups over a run: who had which view at a time, and how many people are behind a question. */
class Views {
  readonly stopped: boolean;
  readonly first: Answers;
  readonly finals: Answers | null;
  readonly lastRound: number;
  /** The moment that gives the result. */
  readonly source: Results["finalSource"];
  /** What everyone said at that moment. */
  readonly last: Answers;
  private readonly told: Set<string>;

  constructor(readonly run: Recorded) {
    const { status, moments, openAnswers, agents } = run;
    this.stopped = status === "failed" || status === "cancelled";
    this.first = moments.find(({ stage }) => stage === "baseline")?.states ?? [];
    this.finals = moments.find(({ stage }) => stage === "final")?.states ?? null;
    this.lastRound = Math.max(0, ...moments.filter(({ stage }) => stage === "round").map(({ round }) => round));
    this.told = new Set(openAnswers.map(({ agentId }) => agentId));
    // A poll that was stopped halfway would speak for only some of the people.
    const answered = known([...(this.finals ?? [])]).filter((state) => this.tells(state)).length;
    this.source = answered > 0 && answered * 2 >= agents.length ? "poll" : this.lastRound > 0 ? "lastRound" : "baseline";
    this.last = this.source === "poll" ? this.finals! : this.source === "lastRound" ? this.after(Infinity) : this.first;
  }

  get discussed(): boolean {
    return this.source !== "baseline";
  }

  /** Whether there are final answers to what only polls ask. */
  get measured(): boolean {
    return this.source === "poll" || (this.source === "baseline" && (this.run.config.rounds === 0 || !this.stopped));
  }

  /** The poll that gives the result, or null without one. */
  get poll(): Answers | null {
    return this.measured ? this.last : null;
  }

  /** Whether an answer of the poll that gives the result says anything. */
  tells({ stage, agentId, stance, sentiment, emotion, confidence, answers }: AgentState): boolean {
    const wasLast = stage === "final" || (stage === "baseline" && this.run.config.rounds === 0);
    return (wasLast && this.told.has(agentId)) || known<unknown>([stance, sentiment, emotion, confidence]).length > 0 || Object.keys(answers).length > 0;
  }

  /** The last view of someone up to a round, without the final poll. */
  at(index: number, round: number): Answer {
    const given = this.run.moments.filter((moment) => moment.stage !== "final" && moment.round <= round).map(({ states }) => states[index]);
    return given.findLast((state) => !!state) ?? this.first[index];
  }
  /** The last view of everyone up to a round. */
  after(round: number): Answer[] {
    return this.run.agents.map((_, index) => this.at(index, round));
  }

  /** What came back on a question, from everyone or from one segment. */
  behind(states: Answers, clear: (state: AgentState) => boolean, gap?: number, segment?: string): Responses {
    const people = this.ofSegment(this.run.agents.map((_, index) => states[index]), segment);
    const answers = known(people);
    const read = answers.filter(clear).length;
    const notReached = this.stopped ? people.filter((state) => state === undefined).length : 0;
    return responsesOf(read, answers.length - read, people.filter((state) => state === null).length, notReached, gap);
  }
  stances(states: Answers, segment?: string): Responses {
    const { support, oppose } = bandsOf(known(this.ofSegment(states, segment)));
    return this.behind(states, ({ stance }) => stance !== null, Math.abs(support.count - oppose.count), segment);
  }
  moods(states: Answers, segment?: string): Responses {
    const moods = moodsOf(known(this.ofSegment(states, segment)));
    return this.behind(states, ({ sentiment }) => sentiment !== null, moods ? Math.abs(moods.positive.count - moods.negative.count) : undefined, segment);
  }

  /** The answers of one segment's people, or of all of them. */
  ofSegment<One>(all: readonly One[], segment?: string): One[] {
    return segment === undefined ? [...all] : all.filter((_, index) => this.run.agents[index].segmentId === segment);
  }

  /** What someone had said of the statement when they wrote. */
  stanceAt(agentId: string, round: number): number | null {
    return this.at(this.run.agents.findIndex(({ id }) => id === agentId), round)?.stance ?? null;
  }
  quote({ id, agentId, content, round }: RecordedPost): Quote {
    return { agentId, agentName: this.name(agentId), text: content, postId: id, round, stance: this.stanceAt(agentId, round) };
  }
  name(agentId: string): string {
    return this.run.agents.find(({ id }) => id === agentId)?.name ?? "";
  }
}

/* The parts of the results */

const isSupport = ({ stance }: AgentState): number | null => (stance === null ? null : Number(bandOf(stance) === "support"));
const sentimentOf = (states: Answers): number | null => average(known(known([...states]).map(({ sentiment }) => sentiment)));

function decisionOf(views: Views, outcome: Outcome): Decision {
  const { id: outcomeId, prompt } = outcome;
  const { first, poll, discussed, run } = views;
  if (outcome.kind === "open") return openOf(views, outcome);
  const answerOf = (state: AgentState) => state.answers[outcomeId];
  const clear = (state: AgentState): boolean => answerOf(state) !== undefined;
  const answersOf = (states: Answers | null) => known(known([...(states ?? [])]).map(answerOf));
  const asked = { first, again: run.again, latest: poll ?? [] };
  const { segments } = run.config.population;
  const [then, now] = [answersOf(first), answersOf(poll)];
  const behindSegment = (segment: string, gap?: number) => poll && views.behind(poll, clear, gap, segment);
  if (outcome.kind === "choice") {
    const tally = (answers: (string | number)[]) => outcome.options.map((option) => answers.filter((one) => one === option).length);
    const [before, after] = [tally(then), tally(now)];
    const responses = poll && views.behind(poll, clear, leadOf(after));
    const baselineResponses = views.behind(first, clear, leadOf(before));
    const top = leaderOf(after);
    return {
      kind: "choice",
      outcomeId,
      prompt,
      responses,
      baselineResponses,
      options: outcome.options.map((option, index) => {
        const baseline = shareOf(before[index], then.length);
        const latest = poll && shareOf(after[index], now.length);
        const change = latest && discussed ? changeOf(baseline, latest) : null;
        const chose = (state: AgentState) => (clear(state) ? Number(answerOf(state) === option) : null);
        return { option, baseline, latest, change, changeBeyondNoise: beyondNoise(asked, change, !!responses?.inDoubt || baselineResponses.inDoubt, chose) };
      }),
      top: top === null ? null : outcome.options[top],
      segments: segments.map(({ id, name }) => {
        const counts = tally(answersOf(poll && views.ofSegment(poll, id)));
        return { segmentId: id, segmentName: name, total: counts.reduce((sum, count) => sum + count, 0), counts, mean: null, responses: behindSegment(id, leadOf(counts)) };
      }),
    };
  }
  const [min, max] = rangeOf(outcome);
  const decimals = max - min <= 2 ? 2 : 1;
  const [before, after] = [then.map(Number), now.map(Number)];
  const [firstMean, mean, spread, middle] = [meanOf(before), meanOf(after), spreadOf(after), median(after)];
  const [responses, baselineResponses] = [poll && views.behind(poll, clear), views.behind(first, clear)];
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
    answered: after.length,
    mean: mean === null ? null : rounded(mean, decimals),
    exactMean: mean === null ? null : rounded(mean),
    spread: spread === null ? null : rounded(spread),
    median: middle === null ? null : rounded(middle, decimals),
    baselineMean: firstMean === null ? null : rounded(firstMean, decimals),
    change,
    changeBeyondNoise: beyondNoise(asked, change, !!responses?.inDoubt || baselineResponses.inDoubt, place),
    distribution: histogramOf(after, min, max),
    segments: segments.map(({ id, name }) => {
      const answers = answersOf(poll && views.ofSegment(poll, id)).map(Number);
      return { segmentId: id, segmentName: name, total: answers.length, counts: [], mean: average(answers, decimals), responses: behindSegment(id) };
    }),
  };
}

/** Only the last poll asks an open question. Its answers are shown even where that poll gives no result. */
function openOf(views: Views, { id: outcomeId, prompt }: Outcome): Decision {
  const { openAnswers, agents, config } = views.run;
  const answers = openAnswers.filter((answer) => answer.outcomeId === outcomeId);
  const unsorted = answers.filter((answer) => answer.unsorted).length;
  const quote = ({ agentId, text }: OpenAnswer): Quote => {
    const index = agents.findIndex(({ id }) => id === agentId);
    const state = views.finals?.[index] ?? views.at(index, Infinity);
    return { agentId, agentName: views.name(agentId), text, postId: null, round: null, stance: state?.stance ?? null };
  };
  const labels = [...new Set(known(answers.map(({ group }) => group)))];
  const groups = labels
    .map((label) => ({ label, own: answers.filter(({ group }) => group === label) }))
    .sort((a, b) => b.own.length - a.own.length);
  const poll = config.rounds === 0 ? views.first : views.finals;
  const responses = poll && views.behind(poll, ({ agentId }) => answers.some((answer) => answer.agentId === agentId));
  return {
    kind: "open",
    outcomeId,
    prompt,
    responses,
    baselineResponses: config.rounds === 0 ? responses : null,
    answered: answers.length,
    groups: groups.map(({ label, own }) => ({ label, share: shareOf(own.length, answers.length - unsorted), quotes: own.slice(0, QUOTES).map(quote) })),
    ungrouped: answers.filter(({ group }) => group === null).map(quote),
    unsorted,
  };
}

function themesOf(views: Views, received: Map<string, Received>): Results["themes"] {
  const { posts, themes, agents } = views.run;
  if (themes.length === 0) return { items: [], otherPosts: null, unsortedPosts: 0 };
  const sorted = posts.filter(({ unsorted }) => !unsorted);
  const writers = new Set(sorted.map(({ agentId }) => agentId));
  const stanceOf = new Map(agents.map(({ id }, index) => [id, views.last[index]?.stance]));
  const score = ({ id }: RecordedPost): number => scoreOf(received.get(id) ?? { replies: 0, agrees: 0, disagrees: 0 });
  const length = ({ content }: RecordedPost): number => Math.min(240, bytesOf(content));
  const items = themes.flatMap(({ id, title, summary }): ThemeResult[] => {
    const own = posts.filter(({ themeId }) => themeId === id);
    if (own.length === 0) return [];
    const authors = [...new Set(own.map(({ agentId }) => agentId))];
    const leans = known(authors.map((author) => stanceOf.get(author)));
    const moods = known(own.map(({ agentId, round }) => views.at(agents.findIndex((agent) => agent.id === agentId), round)?.sentiment));
    const ranked = [...own].sort((a, b) => score(b) - score(a) || length(b) - length(a) || posts.indexOf(a) - posts.indexOf(b));
    const quoted = ranked.filter(({ agentId }, at) => ranked.findIndex((post) => post.agentId === agentId) === at);
    return [
      {
        id,
        title,
        summary,
        authors: shareOf(authors.length, writers.size),
        posts: own.length,
        lean: average(leans),
        leanInDoubt: isMany(authors.length - leans.length, authors.length),
        sentiment: average(moods),
        sentimentInDoubt: isMany(own.length - moods.length, own.length),
        quotes: quoted.slice(0, QUOTES).map((post) => views.quote(post)),
      },
    ];
  });
  return {
    items: items.sort((a, b) => b.authors.count - a.authors.count || b.posts - a.posts || compareText(a.title, b.title)),
    otherPosts: sorted.filter(({ themeId }) => themeId === null).length,
    unsortedPosts: posts.length - sorted.length,
  };
}

function segmentsOf(views: Views): SegmentResult[] {
  const { run, first, last, poll, discussed } = views;
  const choice = run.config.outcomes.find(({ kind }) => kind === "choice");
  return run.config.population.segments.map(({ id, name }) => {
    const [before, now, again] = [first, last, run.again].map((states) => views.ofSegment(states, id));
    const own = known(now);
    const bands = bandsOf(own);
    const change = discussed ? changeOf(bandsOf(known(before)).support, bands.support) : null;
    const responses = views.stances(last, id);
    const chosen = known(poll && choice ? own.map(({ answers }) => answers[choice.id]) : []);
    const counts = choice?.options.map((option) => chosen.filter((one) => one === option).length) ?? [];
    const top = leaderOf(counts);
    return {
      id,
      name,
      size: own.length,
      bands,
      supportChange: change,
      supportChangeBeyondNoise: beyondNoise({ first: before, again, latest: now }, change, responses.inDoubt || views.stances(first, id).inDoubt, isSupport),
      responses,
      sentiment: sentimentOf(now),
      sentimentResponses: views.moods(last, id),
      topDecision: choice && top !== null ? { outcomeId: choice.id, option: choice.options[top], share: shareOf(counts[top], chosen.length) } : null,
      countsOnly: own.length < SMALL_SEGMENT,
    };
  });
}

function voicesOf(views: Views, received: Map<string, Received>, doubtful: boolean): Results["voices"] {
  const { agents, posts } = views.run;
  const all = agents.map((agent, index) => {
    const got = known(posts.filter(({ agentId }) => agentId === agent.id).map(({ id }) => received.get(id)));
    const sum = (what: keyof Received) => got.reduce((total, one) => total + one[what], 0);
    const drew = { replies: sum("replies"), agrees: sum("agrees"), disagrees: sum("disagrees") };
    return { agent, state: views.last[index], drew, score: scoreOf(drew) };
  });
  const everyones = all.reduce((sum, { score }) => sum + score, 0);
  const top = all
    .filter(({ state, score }) => state && score > 0)
    .sort((a, b) => b.score - a.score || compareText(a.agent.name, b.agent.name) || compareText(a.agent.id, b.agent.id))
    .slice(0, TOP_VOICES)
    .map(({ agent: { id, name, occupation, segmentId }, state, drew, score }) => ({
      agentId: id, name, occupation, segmentId, score, share: rounded(score / everyones), ...drew, stance: state!.stance,
    }));
  const wrote = new Set(posts.filter(({ round }) => round > 0).map(({ agentId }) => agentId));
  const spoke = known([...views.last]).filter(({ agentId }) => wrote.has(agentId));
  const [posters, everyone] = [bandsOf(spoke).support, bandsOf(known([...views.last])).support];
  const gap = changeOf(everyone, posters);
  return { top, gap: gap === null ? null : { posters, everyone, gap, inDoubt: doubtful || isMany(spoke.length - posters.total, spoke.length) } };
}

function engagementOf({ moments, posts, reactions }: Recorded): Results["engagement"] {
  const rounds = moments
    .filter(({ stage }) => stage === "round")
    .map(({ round, states }) => {
      const actions = known([...states]).map(({ action }) => action);
      const did = (...some: Action[]) => actions.filter((action) => some.includes(action)).length;
      const [active, participants] = [actions.length - did("idle"), did("post", "reply", "agree", "disagree")];
      const participation = active === 0 ? null : ratio(participants, active);
      return { round, active, participants, participation, posts: did("post"), replies: did("reply"), agrees: did("agree"), disagrees: did("disagree") };
    });
  const sum = (of: "active" | "participants") => rounds.reduce((total, one) => total + one[of], 0);
  const replies = posts.filter(({ parentId }) => parentId !== null).length;
  return {
    posts: posts.length - replies,
    replies,
    reactions: reactions.length,
    participation: sum("active") === 0 ? null : ratio(sum("participants"), sum("active")),
    rounds,
  };
}

/** The results of a run, or null until the first answers are in. `repeated` is what part of the posts repeats an earlier one, which is counted when it is left out. */
export function resultsOf(run: Recorded, repeated = repeatedShare(run.posts.map(({ content }) => content))): Results | null {
  const views = new Views(run);
  const { first, last, poll, discussed, source } = views;
  const now = known([...last]);
  if (now.length === 0) return null;
  const [baseline, latest] = [bandsOf(known([...first])), bandsOf(now)];
  const [responses, baselineResponses] = [views.stances(last), views.stances(first)];
  const doubtful = responses.inDoubt || (discussed && baselineResponses.inDoubt);
  const asked = { first, again: run.again, latest: last };
  const change = discussed ? changeOf(baseline.support, latest.support) : null;
  const received = receivedBy(run.posts, run.reactions);
  const answered = now.filter((state) => views.tells(state)).length;

  const support: Support = {
    latest,
    baseline,
    change,
    changeBeyondNoise: beyondNoise(asked, change, doubtful, isSupport),
    responses,
    baselineResponses,
  };
  const moments: { moment: Pick<Moment, "stage" | "round" | "events">; states: Answers }[] = run.moments
    .filter(({ stage }) => stage === "baseline" || stage === "round" || source === "poll")
    .map((moment) => ({ moment, states: moment.stage === "final" ? moment.states : views.after(moment.round) }));

  const exactMood = (states: Answers) => meanOf(known(known([...states]).map(({ sentiment }) => sentiment)));
  const [mood, firstMood] = [exactMood(last), exactMood(first)];
  const [moods, moodResponses, firstMoodResponses] = [moodsOf(now), views.moods(last), views.moods(first)];
  const felt = known(now.map(({ emotion }) => emotion));
  const emotionCounts = emotions.map((emotion) => felt.filter((one) => one === emotion).length);

  const { population, rounds } = run.config;
  const states = known([...run.moments.flatMap((moment) => moment.states), ...run.again]);
  const lastPoll = rounds > 0 ? views.finals : first;
  const [failed, polled] = [lastPoll?.filter((state) => state === null).length ?? 0, known([...(lastPoll ?? [])]).length];
  const firstSpread = spreadOf(known(first.map((state) => state?.stance)));
  const results: Results = {
    simulationId: run.id,
    status: run.status,
    finalSource: source,
    answered,
    support,
    opinion: moments.map(({ moment: { stage, round, events }, states: said }) => {
      const behind = views.stances(said);
      return {
        stage,
        round,
        label: pointLabel(stage, round),
        events,
        bands: bandsOf(known([...said])),
        meanSentiment: sentimentOf(said),
        consensus: consensusOf(known([...said]), behind.inDoubt),
        responses: behind,
        sentimentResponses: views.moods(said),
      };
    }),
    decisions: run.config.outcomes.map((outcome) => decisionOf(views, outcome)),
    sentiment: {
      mean: mood === null ? null : rounded(mood),
      baselineMean: firstMood === null ? null : rounded(firstMood),
      changeBeyondNoise: beyondNoise(
        asked,
        discussed && mood !== null && firstMood !== null ? mood - firstMood : null,
        moodResponses.inDoubt || firstMoodResponses.inDoubt,
        ({ sentiment }) => (sentiment === null ? null : (sentiment + 1) / 2),
      ),
      responses: moodResponses,
      baselineResponses: firstMoodResponses,
      label: mood === null ? null : sentimentLabel(rounded(mood)),
      positive: moods && moods.positive,
      neutral: moods && moods.neutral,
      negative: moods && moods.negative,
      baseline: moodsOf(known([...first])),
      emotions: emotions.map((emotion, index) => ({ emotion, share: shareOf(emotionCounts[index], felt.length) })),
      emotionResponses: views.behind(last, ({ emotion }) => emotion !== null, leadOf(emotionCounts)),
    },
    consensus: consensusOf(now, responses.inDoubt),
    polarization: polarizationOf(now, responses.inDoubt),
    mindsChanged: discussed ? mindsChangedOf(first, run.again, last, doubtful) : null,
    themes: themesOf(views, received),
    segments: segmentsOf(views),
    voices: voicesOf(views, received, responses.inDoubt),
    notablePosts: notableOf(run.posts, received).map(({ post, reason }): NotablePost => {
      const { agentId, agentName, text, round, stance } = views.quote(post);
      const occupation = run.agents.find(({ id }) => id === agentId)?.occupation ?? "";
      return { postId: post.id, reason, agentId, agentName, occupation, round: round!, text, stance, ...received.get(post.id)! };
    }),
    engagement: engagementOf(run),
    reliability: {
      planned: population.size,
      answered,
      coverage: Math.min(1, ratio(answered, population.size)),
      failedCallRate: ratio(run.usage.failedCalls, run.usage.steps || run.usage.calls + run.usage.failedCalls),
      failedPollRate: polled + failed === 0 ? null : ratio(failed, polled + failed),
      meanConfidence: average(known(known([...(poll ?? [])]).map(({ confidence }) => confidence))),
      confidenceResponses: poll && views.behind(poll, ({ confidence }) => confidence !== null),
      baselineSpread: firstSpread === null ? null : rounded(firstSpread),
      repeatedPosts: rounded(repeated),
      keptStances: states.filter(({ keptStance }) => keptStance).length,
      unclearAnswers: states.reduce((sum, { unclear }) => sum + unclear.length, 0),
      copiedExamples: states.filter(({ copiedExample }) => copiedExample).length,
      usage: run.usage,
      warnings: [],
      issues: run.issues.slice(0, 20),
      caveat,
    },
    report: run.report,
  };
  return { ...results, reliability: { ...results.reliability, warnings: warningsFor(run, results) } };
}

/** The warnings, which look at all of the results. */
function warningsFor({ config, moments, again }: Recorded, results: Results): Results["reliability"]["warnings"] {
  const replied = (states: Answers) => known([...states]).filter(({ action }) => action !== "idle" && action !== "failed");
  const polls = [...moments.filter(({ stage }) => stage !== "round").flatMap(({ states }) => replied(states)), ...replied(again)];
  const closed = config.outcomes.filter(({ kind }) => kind !== "open").length;
  return warningsOf(results, {
    replies: moments.flatMap(({ states }) => replied(states)).length + replied(again).length,
    // Position, mood, emotion, confidence and the closed outcomes.
    points: polls.length * (4 + closed),
    unclear: polls.reduce((sum, { unclear }) => sum + unclear.length, 0),
    polled: replied(moments.find(({ stage }) => stage === "final")?.states ?? []).length,
    discussion: config.rounds > 0,
  });
}

/** The short version for lists. */
export function headlineOf({ support, sentiment, decisions, reliability, report }: Results): Headline {
  const choice = decisions.find((decision) => decision.kind === "choice");
  const top = choice?.kind === "choice" ? choice.options.find(({ option }) => option === choice.top) : undefined;
  return {
    unusable: reliability.warnings.some((warning) => warning.unusable),
    support: support.latest.support,
    supportResponses: support.responses,
    supportChange: support.change,
    supportChangeBeyondNoise: support.changeBeyondNoise,
    sentiment: sentiment.mean,
    sentimentResponses: sentiment.responses,
    sentimentLabel: sentiment.label,
    topDecision: choice && top?.latest ? { outcomeId: choice.outcomeId, option: top.option, share: top.latest } : null,
    topDecisionResponses: choice?.responses ?? null,
    text: report?.headline ?? null,
  };
}
