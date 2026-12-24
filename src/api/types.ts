// Generated from the Rust types in crates/current-core. Do not edit.
// Regenerate with: cargo run -p current-core --example export_types

/** What an agent did in a round. */
export type Action = "post" | "reply" | "agree" | "disagree" | "pass" | "idle" | "failed";

/** A simulated person. */
export type Agent = {
  /** Record id. */
  id: string;
  /** Full name, unique within the simulation. */
  name: string;
  /** Age in years. */
  age: number;
  /** What they do. */
  occupation: string;
  /** Where they live. */
  location: string;
  /** Short character notes: how affected they are, how they take change, how they talk. */
  traits: Array<string>;
  /** Two or three sentences about them. */
  bio: string;
  /** How much others notice them, 0 to 1. */
  influence: number;
  /** How talkative they are, 0 to 1. */
  activity: number;
  /** Segment they belong to. Null for a general population. */
  segmentId: string | null;
};

/** Everything about one agent. */
export type AgentDetail = {
  /** Who they are. */
  agent: Agent;
  /** Name of their segment, if any. */
  segmentName: string | null;
  /** Baseline, each round, then the final poll. Leaves out the first answers asked a second time. */
  trajectory: Array<AgentState>;
  /** What they wrote. */
  posts: Array<PostView>;
  /** Answers to open questions. */
  openAnswers: Array<AgentOpenAnswer>;
  /** Who they follow. */
  following: Array<AgentRef>;
  /** Who follows them. */
  followers: Array<AgentRef>;
};

/** An agent's answer to an open question. */
export type AgentOpenAnswer = {
  /** Which outcome. */
  outcomeId: string;
  /** The question. */
  prompt: string;
  /** What they said. */
  text: string;
};

/** A link to another agent. */
export type AgentRef = {
  /** Agent id. */
  id: string;
  /** Name. */
  name: string;
};

/** Names one agent of a simulation. */
export type AgentRequest = {
  /** Simulation id. */
  id: string;
  /** Agent id. */
  agentId: string;
};

/** An agent's view at one point of the run. */
export type AgentState = {
  /** Whose view this is. */
  agentId: string;
  /** When it was recorded. */
  stage: Stage;
  /** 0 before the discussion. The final answer carries the number of the last round. */
  round: number;
  /**
   * View of the proposition, -1 (against) to 1 (for). Null when they never took a clear
   * position.
   */
  stance: number | null;
  /** Mood, -1 (negative) to 1 (positive). Null when no answer could be read. */
  sentiment: number | null;
  /** Main emotion. Null when no answer could be read. */
  emotion: Emotion | null;
  /** How sure they are, 0 to 1. Null when no answer could be read. */
  confidence: number | null;
  /** What they did this round. */
  action: Action;
  /**
   * Answers to `choice` and `scale` outcomes, keyed by outcome id. Asked in private
   * answers only, so empty during rounds.
   */
  answers: { [key in string]: Answer };
  /** In their words, why their view is what it is. Empty when they did not say. */
  reason: string;
  /** The agent named a new stance without giving a reason, so the old one was kept. */
  keptStance: boolean;
  /**
   * Parts of this answer that were missing or unclear after asking twice: `stance`,
   * `sentiment`, `emotion`, `confidence` or an outcome id. During rounds the earlier
   * value stands in for them.
   */
  unclear: Array<string>;
  /** The answer repeats the format example from the prompt instead of giving a view. */
  copiedExample: boolean;
};

/** An answer to a `choice` outcome (the option's text) or a `scale` outcome (a number). */
export type Answer = number | string;

/** Similar answers to an open question. */
export type AnswerGroup = {
  /** What they have in common. */
  label: string;
  /** Share of the answers that could be sorted. */
  share: Share;
  /** Up to three examples. */
  quotes: Array<Quote>;
};

/** An error that can be shown to a person as it is. */
export type ApiError = {
  /** Category for code to branch on. */
  code: ErrorCode;
  /** Sentence for a person to read, in Current's words only. Complete on its own. */
  message: string;
  /**
   * What exactly went wrong, for code to branch on. For `invalid`, the first reason that
   * a field gives. Null when `code` says it all.
   */
  reason?: ErrorReason | null;
  /**
   * With `stored_key_new_host`, the host that would get what is saved, with its port if it has
   * one, and with `http://` before it when nothing sent there is encrypted. Send it back as
   * `sendKeyTo` to allow that. Null otherwise.
   */
  host?: string | null;
  /** With `host`, what `sendKeyTo` would send there. Null otherwise. */
  heldBack?: HeldBack | null;
  /** Field-level problems. Empty unless `code` is `invalid`. */
  fields: Array<FieldError>;
  /**
   * What the model endpoint said, in its own words, up to 300 characters. Null when it
   * said nothing. Show it as a quote: anyone who runs an endpoint decides what is in it.
   */
  remoteText: string | null;
};

/** About this installation. */
export type AppInfo = {
  /** Version of Current. */
  version: string;
  /** Folder with the database and keys file. */
  dataDir: string;
  /** Whether there is no space and no endpoint yet, and so no simulation either. */
  empty: boolean;
  /**
   * Simulations that this program runs right now. Quitting it ends them. Runs of the MCP
   * server are not among them and go on.
   */
  ownRuns?: Array<string>;
};

/** Stance bands. Support is above +0.2, oppose is below -0.2. */
export type Band = "support" | "neutral" | "oppose";

/** Agents by stance band. */
export type Bands = {
  /** Stance above +0.2. */
  support: Share;
  /** Stance from -0.2 to +0.2. */
  neutral: Share;
  /** Stance below -0.2. */
  oppose: Share;
  /** Mean stance, -1 to 1. Null when there is no one. */
  meanStance: number | null;
};

/** Column of a histogram. */
export type Bin = {
  /** Lowest value in the column. */
  from: number;
  /** Highest value in the column. */
  to: number;
  /** Agents in it. */
  count: number;
};

/** Model calls by step. */
export type CallBreakdown = {
  /** Brief and proposition. */
  prepare: number;
  /** Creating people, eight per call. */
  population: number;
  /** First answers. */
  baseline: number;
  /** First answers again. 0 when first answers are not asked twice. */
  stability: number;
  /** Discussion. */
  rounds: number;
  /** Final poll. 0 without rounds. */
  finalPoll: number;
  /** Themes, and grouping of answers to open questions. */
  themes: number;
  /** Written report. */
  report: number;
};

/** Names two simulations to compare. Differences are `b - a`. */
export type CompareRequest = {
  /** First simulation, usually the original. */
  a: string;
  /** Second simulation, usually the variation. */
  b: string;
};

/** Two simulations side by side. */
export type Comparison = {
  /** First simulation id. */
  a: string;
  /** Second simulation id. */
  b: string;
  /** Factors that differ. */
  factors: Array<FactorDifference>;
  /**
   * Other parts of the setup that differ, for example `Model`. When this is not
   * empty, the difference cannot be put down to the factors alone.
   */
  otherDifferences: Array<string>;
  /**
   * Seeds. A duplicate keeps the seed of its original, simulations made one by one have
   * different ones. Neither is a difference in setup.
   */
  seeds: SeedPair;
  /** Difference in support. */
  support: ShareDelta;
  /** How many of the people asked are behind each side of `support`. */
  supportResponses: ResponsesPair;
  /**
   * Why the difference in support needs care. Null when nothing speaks against it.
   * `missingAnswers` goes before `partialRun`. Every decision has its own.
   */
  caveat: ComparisonCaveat | null;
  /** Difference in each shared `choice` that both final polls answered. */
  decisions: Array<DecisionDelta>;
  /** Difference in each shared `scale` that both final polls asked. */
  scales: Array<ScaleDelta>;
  /** What is not in `decisions` or `scales`, and why. */
  notCompared: Array<NotCompared>;
  /**
   * Which sides have a warning that makes their result unusable, see
   * [`Warning::unusable`]. No difference is called clear then.
   */
  unusable: SidePair;
  /** How many differences have an interval: support, every option and every scale. */
  differences: number;
  /**
   * What `clear` leaves open: that whole runs vary too, and that some of many
   * differences look clear by chance. Null when nothing is clear. `note` ends with it.
   */
  chanceNote: string | null;
  /** One sentence on how to read it. */
  note: string;
};

/** Why a difference cannot be taken as it is. */
export type ComparisonCaveat = "missingAnswers" | "partialRun";

/** A setup in a request. Fields left out take their defaults. */
export type ConfigDraft = Partial<SimulationConfig>;

/** The original of a copy. */
export type CopiedFrom = {
  /** Id of the simulation. */
  id: string;
  /** Its name now. */
  name: string;
};

/** Result of one outcome. */
export type Decision = { kind: "choice";
  /** Outcome id. */
  outcomeId: string;
  /** The question. */
  prompt: string;
  /** Options in the order they were defined. */
  options: Array<OptionResult>;
  /**
   * Most chosen option. Null for a tie, when no one answered or without a final
   * poll.
   */
  top: string | null;
  /** By segment. Empty without segments. */
  segments: Array<SegmentAnswer>;
  /**
   * How many of the people asked are behind the final numbers. Null when there was no
   * poll that asked this and gives the result.
   */
  responses: Responses | null;
  /** The same for the first answers. */
  baselineResponses: Responses | null;
} | { kind: "scale";
  /** Outcome id. */
  outcomeId: string;
  /** The question. */
  prompt: string;
  /** Lowest possible value. */
  min: number;
  /** Highest possible value. */
  max: number;
  /**
   * Decimals of every answer, mean and change on this scale: 2 when the range is 2 or
   * less, otherwise 1. A change that rounds to 0 is none.
   */
  decimals: number;
  /** What the lowest value means. */
  minLabel: string | null;
  /** What the highest value means. */
  maxLabel: string | null;
  /** Agents behind the final answers. 0 when there was no final poll. */
  answered: number;
  /** Final mean. Null when no one answered or there was no final poll. */
  mean: number | null;
  /** Final median. Null when no one answered or there was no final poll. */
  median: number | null;
  /** Final mean with four decimals, for calculations. Null like `mean`. */
  exactMean: number | null;
  /** How far the final answers are apart: their standard deviation. Null like `mean`. */
  spread: number | null;
  /** First mean. Null when no one answered. */
  baselineMean: number | null;
  /**
   * Difference between the means, rounded once. Null without a discussion or a final
   * mean.
   */
  change: number | null;
  /**
   * Whether the change is more than answers that vary when a question is asked twice:
   * compared with the first answers and with the repeated ones, more of those who moved went
   * this way than a fair coin would explain. False when either poll is in doubt. Null when
   * first answers were not asked twice, or without a change.
   */
  changeBeyondNoise: boolean | null;
  /** Final answers by value. */
  distribution: Array<Bin>;
  /** By segment. Empty without segments. */
  segments: Array<SegmentAnswer>;
  /**
   * How many of the people asked are behind the final numbers. Null when there was no
   * poll that asked this and gives the result.
   */
  responses: Responses | null;
  /** The same for the first answers. */
  baselineResponses: Responses | null;
} | { kind: "open";
  /** Outcome id. */
  outcomeId: string;
  /** The question. */
  prompt: string;
  /** Agents who answered. */
  answered: number;
  /** Similar answers together, largest first. */
  groups: Array<AnswerGroup>;
  /** Answers that are in no group. All of them when grouping did not run. */
  ungrouped: Array<Quote>;
  /**
   * How many of `ungrouped` could not be sorted, because the model gave no usable
   * reply for them or skipped them. The shares of the groups leave them out. The others
   * are there because grouping did not run, or because they fit no group, which only
   * runs of an earlier version can say.
   */
  unsorted: number;
  /**
   * How many of the people asked are behind the final numbers. Null when there was no
   * poll that asked this and gives the result.
   */
  responses: Responses | null;
  /**
   * The same for the first answers. Null after a discussion, because only the
   * last poll asks open questions.
   */
  baselineResponses: Responses | null;
};

/** A `choice` both simulations asked. */
export type DecisionDelta = {
  /** The question. */
  prompt: string;
  /** Options both have. */
  options: Array<OptionDelta>;
  /** How many of the people asked are behind each side. */
  responses: ResponsesPair;
  /**
   * Why these differences need care. Null when nothing speaks against them.
   * `missingAnswers` goes before `partialRun`.
   */
  caveat: ComparisonCaveat | null;
};

/** Confirms a deletion. */
export type Deleted = {
  /** Id of the deleted record. */
  id: string;
};

/** A difference with its 95% interval. */
export type Difference = {
  /** The difference. */
  delta: number;
  /** Lower end of the interval. */
  low: number;
  /** Upper end of the interval. */
  high: number;
};

/** The fixed set of emotions an agent can report. */
export type Emotion = "enthusiastic" | "hopeful" | "curious" | "neutral" | "skeptical" | "anxious" | "frustrated" | "angry";

/** One emotion's part of the mix. */
export type EmotionShare = {
  /** Emotion. */
  emotion: Emotion;
  /** Agents who feel it most. */
  share: Share;
};

/** Body of a route that takes nothing. */
export type Empty = Record<string, never>;

/** How much people had to say. */
export type Engagement = {
  /** Posts, including each agent's first reaction. */
  posts: number;
  /** Replies. */
  replies: number;
  /** Agreements and disagreements. */
  reactions: number;
  /** Participants among online agents over all rounds. Null without rounds. */
  participation: number | null;
  /** Per round. */
  rounds: Array<RoundActivity>;
};

/** Stable, machine-readable error categories. */
export type ErrorCode = "invalid" | "not_found" | "conflict" | "provider" | "busy" | "over_limit" | "storage" | "internal";

/**
 * What exactly went wrong, where a program does something about it. The sentences beside it
 * are for people and may be reworded at any time.
 */
export type ErrorReason = "newer_data" | "disk_full" | "database_busy" | "looks_like_key" | "parts_in_url" | "stored_key_new_host" | "key_rejected" | "timeout" | "endpoint_setup" | "internal" | "interrupted" | "revision_changed" | "already_running" | "already_completed";

/** Expected cost of a run. */
export type Estimate = {
  /**
   * Model calls planned in total: one for each step. Second questions come on top, see
   * `secondQuestionCalls`.
   */
  calls: number;
  /**
   * Most calls that second questions can add. Someone whose answer is missing something
   * or is unclear is asked once more, so this is one for each person in each poll, one
   * for each person online in a round, one for the brief and one for the report. 0 in the
   * best case.
   */
  secondQuestionCalls: number;
  /**
   * Requests the run cannot pass without retries, whatever the model replies: every step
   * asked twice, all people created twice and everyone online posting in every round.
   * This is the figure `maxCalls` of `simulations/run` is compared with. Requests that
   * fail and are sent again come on top.
   */
  maxCalls: number;
  /** Calls by step. */
  breakdown: CallBreakdown;
  /** Rough number of tokens sent. */
  promptTokens: number;
  /** Rough number of tokens received. Reasoning models use more. */
  completionTokens: number;
  /** Agents active in a round without news. */
  activePerRound: number;
  /** Head count per segment. Empty without segments. */
  segments: Array<SegmentSize>;
  /** Things to consider before running, such as very small segments. */
  warnings: Array<string>;
  /** Everything `simulations/run` would refuse this setup for. Empty when it can run. */
  problems: Array<FieldError>;
  /** Whether there are no problems. */
  ready: boolean;
};

/** Setup to estimate: a saved simulation, a setup, or changes to a saved one. */
export type EstimateRequest = {
  /**
   * Simulation the setup belongs to, if it is saved. Adds a warning when the question or
   * a factor value changed since the user's statement was written.
   */
  id?: string | null;
  /** Setup. It does not have to be complete. Without it, the setup saved under `id` counts. */
  config?: ConfigDraft | null;
};

/** News that reaches every agent at the start of a round. */
export type Event = {
  /** Id, unique within the simulation. Filled in when missing. */
  id: string;
  /** Round it happens in, counted from 1. */
  round: number;
  /** What agents hear. */
  content: string;
};

/** File type of an export. */
export type ExportFormat = "markdown" | "json";

/** Exports a simulation. */
export type ExportRequest = {
  /** Simulation id. */
  id: string;
  /** File type. */
  format: ExportFormat;
};

/** A file for the caller to save. */
export type ExportedFile = {
  /** Suggested file name. */
  fileName: string;
  /** Media type. */
  mediaType: string;
  /** Text of the file. */
  content: string;
};

/** A variable of the scenario, held true for every agent from the start. */
export type Factor = {
  /** Id, unique within the simulation. Filled in when missing. */
  id: string;
  /** What varies, for example `Price`. */
  name: string;
  /** Its value in this run, for example `$49 a month, up from $39`. */
  value: string;
  /** Optional extra detail. */
  note: string | null;
};

/**
 * A factor that differs between two simulations. When the notes differ, the values carry
 * them in parentheses.
 */
export type FactorDifference = {
  /** Factor name. */
  name: string;
  /** Value in the first simulation. Null when it has no such factor. */
  a: string | null;
  /** Value in the second simulation. Null when it has no such factor. */
  b: string | null;
};

/** A validation problem tied to one input. */
export type FieldError = {
  /** Path of the input in the request, for example `config.outcomes[0].options`. */
  field: string;
  /** What is wrong and how to fix it. */
  message: string;
  /** For code to branch on, where `message` alone is not enough. Null for most problems. */
  reason?: ErrorReason | null;
};

/** Where the final numbers come from. */
export type FinalSource = "poll" | "lastRound" | "baseline";

/** One finding with the posts behind it. */
export type Finding = {
  /** The finding in one short sentence. */
  title: string;
  /** What supports it. */
  detail: string;
  /** Posts it rests on. Only posts that exist. */
  evidence: Array<Quote>;
};

/** Agents who went from one band to another. Includes those who stayed. */
export type Flow = {
  /** Band before discussion. */
  from: Band;
  /** Band at the end. */
  to: Band;
  /** How many. */
  count: number;
};

/** One follow link. The follower sees the followee's posts. */
export type Follow = {
  /** Who follows. */
  followerId: string;
  /** Who is followed. */
  followeeId: string;
};

/** Agents, who follows whom, and every moment of the run. */
export type Graph = {
  /** Simulation id. */
  simulationId: string;
  /** Agents. */
  agents: Array<Agent>;
  /**
   * Position and follower count of every agent, in the order of `agents`. People of one
   * segment are together, and those who follow each other are closer.
   */
  layout: Array<GraphNode>;
  /** Segments, for names and grouping. */
  segments: Array<Segment>;
  /** Follow links. */
  follows: Array<Follow>;
  /** Baseline, each round, then the final poll. Without the first `after` ones. */
  frames: Array<GraphFrame>;
  /**
   * Tells this run from an earlier or a later one of the same simulation. Send it back
   * with `after`.
   */
  run?: string;
  /**
   * How many frames are left out because the caller has them. When it is above 0, `agents`,
   * `layout`, `segments` and `follows` are empty: they are as in the graph the caller has.
   */
  after?: number;
  /** How many frames the run has so far, those left out included. */
  frameCount?: number;
};

/** The population at one moment. */
export type GraphFrame = {
  /** `baseline`, `round` or `final`. */
  stage: Stage;
  /** Round number. 0 for the baseline. */
  round: number;
  /** Label for the scrubber. */
  label: string;
  /** News that arrived in this round. */
  events: Array<string>;
  /** Agents by band. */
  bands: Bands;
  /** Every agent that has a view, including those carried forward. */
  states: Array<GraphState>;
  /** Replies and reactions of this round. */
  interactions: Array<Interaction>;
};

/** Where to draw an agent. The same on every call and in every frame. */
export type GraphNode = {
  /** Agent id. */
  agentId: string;
  /** Centre from the left edge, 0 to 1. Meant for an area half as wide again as high. */
  x: number;
  /** Centre from the top edge, 0 to 1. */
  y: number;
  /** Agents who follow this one. */
  followers: number;
};

/** Which graph to return, and which part of it. */
export type GraphRequest = {
  /** Simulation id. */
  id: string;
  /** The `run` of the graph the caller has. */
  run?: string | null;
  /**
   * How many of its frames the caller has. Frames do not change, so only later ones come.
   * Without it, or when `run` is another one by now, the whole graph comes.
   */
  after?: number | null;
};

/** An agent's view in a graph frame. */
export type GraphState = {
  /** Agent id. */
  agentId: string;
  /** Stance, -1 to 1. Null when they never took a clear position. */
  stance: number | null;
  /** Sentiment, -1 to 1. Null when they gave none. */
  sentiment: number | null;
  /** Main emotion. Null when they gave none. */
  emotion: Emotion | null;
  /** What they did in this frame. */
  action: Action;
};

/** Key numbers for lists. */
export type Headline = {
  /**
   * Whether the result should not be used at all, see [`Warning::unusable`]. Show it before
   * the numbers. Null when that is not known, in runs from before this was stored.
   */
  unusable?: boolean | null;
  /** Support share so far. */
  support: Share;
  /**
   * How many of the people asked are behind `support`. Null in runs from before this was
   * stored.
   */
  supportResponses: Responses | null;
  /** Change since the first answers. Null without a discussion or without clear answers. */
  supportChange: number | null;
  /** See [`Support::change_beyond_noise`]. Null also in runs from before this was stored. */
  supportChangeBeyondNoise: boolean | null;
  /** Mean sentiment. Null when no one gave a clear answer. */
  sentiment: number | null;
  /** How many people are behind `sentiment`. Null in runs from before this was stored. */
  sentimentResponses: Responses | null;
  /** Sentiment in words. Null without a mean. */
  sentimentLabel: string | null;
  /** Most chosen option of the first `choice` outcome. */
  topDecision: TopDecision | null;
  /**
   * How many of the people asked are behind `top_decision`. Also there without one, when
   * options tied for the most answers: that question got clear answers, but has no top.
   * Null without a `choice` outcome or a poll that asked it, and in runs from before this
   * was counted.
   */
  topDecisionResponses: Responses | null;
  /** The report's headline, once written. */
  text: string | null;
};

/** What was saved for one host and is kept from another one. */
export type HeldBack = "key" | "headers" | "both";

/** Names one record. */
export type IdRequest = {
  /** Record id. */
  id: string;
};

/** An edge drawn for one round. */
export type Interaction = {
  /** Who acted. */
  fromId: string;
  /** Whose post it was about. */
  toId: string;
  /** What they did. */
  kind: InteractionKind;
  /** The post it was about. */
  postId: string;
};

/** How one agent engaged with another. */
export type InteractionKind = "reply" | "agree" | "disagree";

/** A step that failed after retries. */
export type Issue = {
  /** Step it happened in. */
  phase: Phase;
  /** Round, when it happened during the discussion. */
  round: number | null;
  /** Agent it concerns, if any. */
  agentId: string | null;
  /** What went wrong. */
  message: string;
  /**
   * What the endpoint said about it, in its own words, up to 300 characters. Null when
   * it said nothing.
   */
  remoteText: string | null;
};

/** Where a provider's API key comes from. */
export type KeySource = "stored" | "env" | "none";

/** The lists of spaces and simulations, or what changed in them. */
export type Library = {
  /** Names this state of the lists. Send it as `since` next time. */
  version: string;
  /**
   * Whether `simulations` has every simulation. It does without `since`, and after one was
   * deleted. Otherwise it has the new and changed ones, to put in by id.
   */
  whole: boolean;
  /** Every space, oldest first. Null when nothing changed. */
  spaces: Array<Space> | null;
  /**
   * Simulations without their setup, newest first by `createdAt`. Empty when nothing
   * changed.
   */
  simulations: Array<SimulationSummary>;
};

/** Asks for the lists of spaces and simulations. */
export type LibraryRequest = {
  /** The `version` of the answer the caller has. Without it, everything comes. */
  since?: string | null;
};

/** Whether discussion changed views. */
export type MindsChanged = {
  /** Agents whose final band differs from their first one, among those with both. */
  changed: Share;
  /**
   * Agents whose band differed when the first question was simply asked twice.
   * Null when first answers were not asked twice.
   */
  noise: Share | null;
  /**
   * `changed - noise` with its interval (Newcombe's hybrid score interval). Null when
   * noise is unknown.
   */
  overNoise: Difference | null;
  /**
   * Whether the change is larger than the noise: the interval of `over_noise` is above 0
   * and the result is not `in_doubt`. False also means that the two cannot be told apart.
   * Null when noise is unknown.
   */
  detectable: boolean | null;
  /**
   * Whether people without a clear position, at the start or at the end, could change
   * this.
   */
  inDoubt: boolean;
  /** Movement between bands. Always nine entries. */
  flows: Array<Flow>;
  /** One sentence on how to read it. */
  note: string;
};

/** Models an endpoint offers. */
export type ModelList = {
  /** Models for conversation, the newest first where the endpoint gives dates, by name if not. */
  models: Array<string>;
  /**
   * Something to know although it worked, as in a connection test. Null when there is
   * nothing.
   */
  warning?: string | null;
  /** The parts of `warning`, each with a word for code to branch on. */
  warnings?: Array<ProviderWarning>;
};

/**
 * People by how they feel. The limits are those of the sentiment label, so one person
 * alone has the label of their group.
 */
export type Moods = {
  /** Sentiment of +0.2 and above. */
  positive: Share;
  /** Sentiment between -0.2 and +0.2, without the ends. */
  neutral: Share;
  /** Sentiment of -0.2 and below. */
  negative: Share;
};

/** A question, or a part of it, that a comparison leaves out. */
export type NotCompared = {
  /** The question. */
  prompt: string;
  /** Why. */
  reason: NotComparedReason;
  /** The same as a sentence for a person. */
  message: string;
};

/** Why a question is not compared. */
export type NotComparedReason = "open" | "onlyInFirst" | "onlyInSecond" | "differentKind" | "differentScale" | "differentOptions" | "noFinalPoll";

/** A post that others responded to. */
export type NotablePost = {
  /** Post id. */
  postId: string;
  /** Why it is here. */
  reason: NotableReason;
  /** Who wrote it. */
  agentId: string;
  /** Their name. */
  agentName: string;
  /** Their occupation. */
  occupation: string;
  /** Round it was written in. 0 for a first reaction, from before the discussion. */
  round: number;
  /** Text. */
  text: string;
  /** The author's stance at the time. Null when they had not taken a clear one. */
  stance: number | null;
  /** Replies from others. */
  replies: number;
  /** Agreements from others. */
  agrees: number;
  /** Disagreements from others. */
  disagrees: number;
};

/** Why a post stands out. */
export type NotableReason = "mostReplies" | "mostAgreement" | "mostDisagreement" | "nextByScore";

/** One point of the opinion chart. */
export type OpinionPoint = {
  /** When. `final` is the private poll, drawn after the last round. */
  stage: Stage;
  /** Round number. 0 for the baseline. */
  round: number;
  /** Label for the axis. */
  label: string;
  /** Agents by band. Agents who were not active keep their last view. */
  bands: Bands;
  /** Mean sentiment, -1 to 1. Null when no one gave a clear one. */
  meanSentiment: number | null;
  /**
   * How many people are behind `bands`, and so behind `consensus`. In a round, someone
   * counts as clear when they ever took a clear position.
   */
  responses: Responses;
  /** The same for `mean_sentiment`. */
  sentimentResponses: Responses;
  /**
   * Whether people agree with each other at this point. The last point has the same
   * values as `consensus` of the results.
   */
  consensus: Score;
  /** News that arrived at the start of this round. */
  events: Array<string>;
};

/** One option in both simulations. */
export type OptionDelta = {
  /** Option text. */
  option: string;
  /** Difference. */
  change: ShareDelta;
};

/** How one option of a `choice` did. */
export type OptionResult = {
  /** Option text. */
  option: string;
  /**
   * Final share. Null when the run ended before enough people answered the final poll:
   * the discussion does not ask this question, so there is no newer answer than the
   * first one.
   */
  latest: Share | null;
  /** First share. */
  baseline: Share;
  /**
   * Difference. Null without a discussion or a final share, or when no one gave a clear
   * answer on one side.
   */
  change: number | null;
  /**
   * Whether the change is more than answers that vary when a question is asked twice:
   * compared with the first answers and with the repeated ones, more of those who moved went
   * this way than a fair coin would explain. False when either poll is in doubt. Null when
   * first answers were not asked twice, or without a change.
   */
  changeBeyondNoise: boolean | null;
};

/** Something the simulation measures. */
export type Outcome = {
  /** Id, unique within the simulation. Filled in when missing. */
  id: string;
  /** How it is answered. */
  kind: OutcomeKind;
  /** The question put to each agent. */
  prompt: string;
  /** Options for a `choice`. Empty for other kinds. */
  options: Array<string>;
  /** Lowest value of a `scale`. Defaults to 0. */
  scaleMin: number | null;
  /** Highest value of a `scale`. Defaults to 10. */
  scaleMax: number | null;
  /** What the lowest value means. */
  minLabel: string | null;
  /** What the highest value means. */
  maxLabel: string | null;
};

/** How an outcome is answered. */
export type OutcomeKind = "choice" | "scale" | "open";

/** The post a reply answers. */
export type ParentPost = {
  /** Post id. */
  id: string;
  /** Author's id. */
  agentId: string;
  /** Author's name. */
  agentName: string;
  /** Text, shortened. */
  excerpt: string;
};

/** Step of a run. */
export type Phase = "idle" | "preparing" | "population" | "baseline" | "stability" | "rounds" | "final" | "themes" | "report" | "done";

/** Who takes part. */
export type Population = {
  /** Number of agents, 4 to 200. */
  size: number;
  /** Groups. Empty means one general, varied population. */
  segments: Array<Segment>;
};

/** Asks the model for segments that fit a question. */
export type PopulationSuggest = {
  /** What the user wants to learn. */
  question: string;
  /** Background. */
  context?: string | null;
  /** Who should be asked, in the user's words. */
  audience?: string | null;
  /** Provider to ask. */
  providerId: string;
  /** Model to ask. Defaults to the provider's. */
  model?: string | null;
  /** How many segments, 2 to 8. The model picks 3 to 5 when left out. */
  count?: number | null;
};

/** Original post or reply. */
export type PostKind = "post" | "reply";

/** Posts in the order they were written. */
export type PostList = {
  /** This page. */
  posts: Array<PostView>;
  /** Posts that match, over all pages. */
  total: number;
};

/** A post with what is needed to show it. */
export type PostView = {
  /** Author's name. */
  agentName: string;
  /** Author's occupation. */
  occupation: string;
  /** Author's segment, if any. */
  segmentId: string | null;
  /** Author's stance when they wrote it. Null when they had not taken a clear one. */
  stance: number | null;
  /** What it answers. Null for a new post. */
  parent: ParentPost | null;
  /** Replies from others. */
  replies: number;
  /** Agreements from others. */
  agrees: number;
  /** Disagreements from others. */
  disagrees: number;
  /** Record id. */
  id: string;
  /** Order within the simulation, counted from 1. */
  seq: number;
  /** Round it was written in. */
  round: number;
  /** Author. */
  agentId: string;
  /** Post or reply. */
  kind: PostKind;
  /** The post a reply answers. */
  parentId: string | null;
  /** Text. */
  content: string;
  /** Theme it was sorted into, if any. */
  themeId: string | null;
};

/** Which posts to return. */
export type PostsRequest = {
  /** Simulation id. */
  id: string;
  /** Only this round. 0 is the first answers. */
  round?: number | null;
  /** Only this author. */
  agentId?: string | null;
  /** Only this theme. `other` for posts without one. */
  themeId?: string | null;
  /** Only posts or only replies. */
  kind?: PostKind | null;
  /** Skip this many. */
  offset?: number | null;
  /** Return at most this many, up to 1000. Defaults to 200. */
  limit?: number | null;
};

/** How far a run has come. */
export type Progress = {
  /** Current step. */
  phase: Phase;
  /** Rounds fully finished. 0 while the first answers are collected. */
  round: number;
  /** Rounds the run will have. */
  totalRounds: number;
  /** Work items finished in the current step. */
  stepDone: number;
  /** Work items in the current step. */
  stepTotal: number;
  /** Overall progress, 0 to 1. Never goes backwards. */
  fraction: number;
  /** One line for people, for example `Round 3 of 6`. */
  message: string;
};

/** A configured model endpoint. Never carries a key. */
export type Provider = {
  /** Record id. */
  id: string;
  /** Display name. */
  name: string;
  /** Wire protocol. */
  kind: ProviderKind;
  /** Base URL, without the route. */
  baseUrl: string;
  /** Model used when a simulation does not name one. */
  defaultModel: string;
  /** Models offered in pickers. */
  models: Array<string>;
  /**
   * Extra request headers. Every value counts as a credential and reads as `[hidden]`,
   * except those of a few harmless names such as `anthropic-version` or `x-title`.
   */
  headers: { [key in string]: string };
  /** Environment variable to read the key from, if any. */
  apiKeyEnv: string | null;
  /** Where the key comes from right now. */
  keySource: KeySource;
  /**
   * Something about these settings the user should know, such as what is sent
   * without encryption. Null when there is nothing. It does not keep the endpoint from working.
   */
  warning: string | null;
  /** The parts of `warning`, each with a word for code to branch on. */
  warnings?: Array<ProviderWarning>;
  /**
   * What is still to do before it is sure to work. It can be saved without, and a run
   * needs only a model, which the simulation can name as well. Empty when nothing is.
   */
  missing?: Array<ProviderStep>;
  /**
   * When a connection test last passed with this format, address, key and these headers. A
   * run that got answers counts as one. Null when none did, when one of them changed since,
   * or when the key was rejected later. RFC 3339 UTC.
   */
  testedAt?: string | null;
  /** Seconds to wait for one reply before trying again. */
  timeoutSecs: number;
  /** RFC 3339 UTC. */
  createdAt: string;
  /** RFC 3339 UTC. */
  updatedAt: string;
};

/**
 * Values for a provider. All are optional so that the same shape works for creating,
 * changing and testing one. Creating needs `name`, `kind` and `baseUrl`.
 */
export type ProviderDraft = {
  /** Display name. */
  name?: string | null;
  /** Wire protocol. */
  kind?: ProviderKind | null;
  /** Base URL, for example `http://localhost:11434/v1`. */
  baseUrl?: string | null;
  /** Model used when a simulation does not name one. */
  defaultModel?: string | null;
  /** Models offered in pickers. */
  models?: Array<string> | null;
  /**
   * All extra headers. Values are kept with the API keys and read as `[hidden]`, except
   * for a few harmless names. Send `[hidden]` to keep a stored value.
   */
  headers?: { [key in string]: string } | null;
  /** API key to save. An empty string removes it. Never returned by any route. */
  apiKey?: string | null;
  /**
   * Environment variable to read the key from. An empty string clears it. A saved
   * key wins over it.
   */
  apiKeyEnv?: string | null;
  /** Seconds to wait for one reply, 5 to 1800. Defaults to 120. */
  timeoutSecs?: number | null;
};

/** Which wire protocol an endpoint speaks. */
export type ProviderKind = "openai" | "anthropic";

/** Starting values for the provider form. */
export type ProviderPreset = {
  /** Stable id, for example `ollama`. */
  id: string;
  /** Display name. */
  name: string;
  /** Wire protocol. */
  kind: ProviderKind;
  /** Base URL. Empty for the custom preset. */
  baseUrl: string;
  /** Whether the endpoint runs on this machine. */
  local: boolean;
  /** Whether the endpoint refuses requests without a key. */
  needsKey: boolean;
  /** Environment variable people usually keep this key in. */
  apiKeyEnv: string | null;
  /** Page where a key is created or the server is downloaded. */
  url: string | null;
};

/**
 * Names an endpoint to talk to: a saved provider, unsaved form values, or a saved
 * provider with unsaved changes on top.
 */
export type ProviderProbe = {
  /** Saved provider. */
  id?: string | null;
  /** Unsaved values. */
  draft?: ProviderDraft | null;
  /**
   * Model to test. Defaults to the provider's default. When there is none either, the test
   * checks only the address and the key.
   */
  model?: string | null;
  /**
   * The new host that may get the stored key, as `host` of the refusal names it. Without
   * it, nothing is sent when the draft names another host than the saved endpoint.
   */
  sendKeyTo?: string | null;
};

/** Something still to do for an endpoint. */
export type ProviderStep = "test" | "model";

/** Outcome of a connection test. */
export type ProviderTestResult = {
  /** Whether the endpoint replied as it should. */
  ok: boolean;
  /** Model that was asked. Empty when the test was without one. */
  model: string;
  /**
   * What a test without a model says about the key: true when the endpoint accepts it,
   * false when that stayed open, mostly because it lists its models to anyone. A wrong key
   * then shows only with a model. Null when there is no key, when a model replied, and when
   * the test failed.
   */
  keyChecked?: boolean | null;
  /** Time to the reply. */
  latencyMs: number;
  /** What went wrong, in Current's words. Null when it worked. */
  error: string | null;
  /** What exactly went wrong, for code to branch on. Null when nothing depends on it. */
  errorReason?: ErrorReason | null;
  /**
   * What the endpoint said about it, in its own words, up to 300 characters. Null when
   * it said nothing.
   */
  remoteText: string | null;
  /**
   * Something to know even when it worked, such as what is sent without encryption. Null when
   * there is nothing.
   */
  warning: string | null;
  /** The parts of `warning`, each with a word for code to branch on. */
  warnings?: Array<ProviderWarning>;
};

/** Changes a provider. Fields left out stay as they are. */
export type ProviderUpdate = {
  /** Provider id. */
  id: string;
  /**
   * The new host that may get the stored key, as `host` of the refusal names it. Without
   * it, a change that would send the stored key to another host is refused.
   */
  sendKeyTo?: string | null;
  /** Display name. */
  name?: string | null;
  /** Wire protocol. */
  kind?: ProviderKind | null;
  /** Base URL, for example `http://localhost:11434/v1`. */
  baseUrl?: string | null;
  /** Model used when a simulation does not name one. */
  defaultModel?: string | null;
  /** Models offered in pickers. */
  models?: Array<string> | null;
  /**
   * All extra headers. Values are kept with the API keys and read as `[hidden]`, except
   * for a few harmless names. Send `[hidden]` to keep a stored value.
   */
  headers?: { [key in string]: string } | null;
  /** API key to save. An empty string removes it. Never returned by any route. */
  apiKey?: string | null;
  /**
   * Environment variable to read the key from. An empty string clears it. A saved
   * key wins over it.
   */
  apiKeyEnv?: string | null;
  /** Seconds to wait for one reply, 5 to 1800. Defaults to 120. */
  timeoutSecs?: number | null;
};

/** Something to know about an endpoint that does not keep it from working. */
export type ProviderWarning = {
  /** For code to branch on. */
  reason: ProviderWarningReason;
  /** For people. */
  message: string;
};

/** What a warning about an endpoint is about. */
export type ProviderWarningReason = "unencrypted" | "looks_like_key";

/** Something an agent said, with its source. */
export type Quote = {
  /** Who said it. */
  agentId: string;
  /** Their name. */
  agentName: string;
  /** Text. */
  text: string;
  /** Post it comes from. Null for private answers. */
  postId: string | null;
  /** Round of the post. Null for private answers. */
  round: number | null;
  /** The speaker's stance at the time. Null when they had not taken a clear one. */
  stance: number | null;
};

/** How much weight the run can bear. */
export type Reliability = {
  /** Agents the user asked for. */
  planned: number;
  /**
   * Agents behind the final numbers: those with at least one clear answer. See
   * `responses` for a single question.
   */
  answered: number;
  /** `answered / planned`. */
  coverage: number;
  /**
   * Steps that failed after every retry, among all steps tried. A step is one answer of
   * one person, one batch of new people and so on, however many calls it took.
   */
  failedCallRate: number;
  /**
   * People whose answer failed in the poll that gives the result, among those asked: the
   * final poll, or the first answers without a discussion. Null when that poll was not
   * taken.
   */
  failedPollRate: number | null;
  /**
   * Mean confidence in the final answers that state one, 0 to 1. Null when none does, and
   * after a discussion without a final poll, because rounds do not ask for it.
   */
  meanConfidence: number | null;
  /** How many people are behind `mean_confidence`. Null when no poll gives the result. */
  confidenceResponses: Responses | null;
  /**
   * Spread of the first answers (standard deviation of stance, 0 to 1). Null when no one
   * took a clear position.
   */
  baselineSpread: number | null;
  /** Share of posts that nearly repeat an earlier one. */
  repeatedPosts: number;
  /** Times an agent named a new stance without a reason and kept the old one. */
  keptStances: number;
  /**
   * Parts of answers (stance, mood, emotion, confidence or an outcome) that stayed
   * missing or unclear after asking twice. They are left out of the numbers.
   */
  unclearAnswers: number;
  /** Answers that only repeat the format example from the prompt. */
  copiedExamples: number;
  /** Tokens, calls and time. */
  usage: Usage;
  /** Things to be careful about, most important first. */
  warnings: Array<Warning>;
  /** Steps that failed, up to 20. */
  issues: Array<Issue>;
  /** What simulated people can and cannot tell you. */
  caveat: string;
};

/** The written report. Describes simulated reactions, never a forecast. */
export type Report = {
  /** The result in one line. */
  headline: string;
  /** A short paragraph. */
  summary: string;
  /** Three to five findings. */
  findings: Array<Finding>;
  /** What could go wrong. */
  risks: Array<string>;
  /** What to do or check next. */
  recommendations: Array<string>;
  /** How sure the reader can be, and why. */
  confidenceNote: string;
  /**
   * Sentences that are not in this report, because the model stated a number in them that
   * it was not given. 0 for reports from before this was checked.
   */
  leftOut: number;
};

/**
 * What came back from the people who were asked a question. `clear`, `unclear` and
 * `no_reply` add up to `asked`. Shares and means cover the clear answers only.
 */
export type Responses = {
  /** People who were asked. */
  asked: number;
  /** Those whose answer could be read. */
  clear: number;
  /** Those who replied, but gave no clear answer to this question, even when asked twice. */
  unclear: number;
  /** Those without a reply, or with one that could not be read at all. */
  noReply: number;
  /** People of this run who were not asked, because it stopped first. Not part of `asked`. */
  notReached: number;
  /**
   * Whether the people without a clear answer could change how the result reads: with
   * those not reached, they are at least a tenth of everyone, or at least as many as lie
   * between the first and the second option, for the statement between support and oppose.
   * In the poll that gives the result, a question in doubt has a `missingAnswers` warning,
   * and mood, emotion or confidence in doubt a `missingMood` one.
   */
  inDoubt: boolean;
};

/** [`Responses`] in the two simulations of a comparison. Null where a side has no result. */
export type ResponsesPair = {
  /** First simulation. */
  a: Responses | null;
  /** Second simulation. */
  b: Responses | null;
};

/** Every metric of a run, plus the written report. */
export type Results = {
  /** Which simulation. */
  simulationId: string;
  /** Its status when the results were computed. */
  status: SimulationStatus;
  /** Where the final numbers come from. */
  finalSource: FinalSource;
  /** Agents behind the final numbers: those with at least one clear answer. */
  answered: number;
  /** Support, neutral and oppose. */
  support: Support;
  /** Opinion over the run. */
  opinion: Array<OpinionPoint>;
  /** One entry per outcome. */
  decisions: Array<Decision>;
  /** Mood. */
  sentiment: Sentiment;
  /** Whether people agree with each other. */
  consensus: Score;
  /** Whether there are two camps. */
  polarization: Score;
  /**
   * Whether discussion changed views. Null without a discussion, or when no one took a
   * clear position both before and after it.
   */
  mindsChanged: MindsChanged | null;
  /** What people wrote about. */
  themes: Themes;
  /** By segment. Empty without segments. */
  segments: Array<SegmentResult>;
  /** Whose posts drew engagement. */
  voices: Voices;
  /**
   * Up to five posts that drew the most responses, each once. Empty when no one
   * responded to anyone.
   */
  notablePosts: Array<NotablePost>;
  /** Activity. */
  engagement: Engagement;
  /** How much weight the run can bear. */
  reliability: Reliability;
  /** Written report. Null until it is written, or when that step failed. */
  report: Report | null;
};

/** Activity in one round. */
export type RoundActivity = {
  /** Round number, from 1. */
  round: number;
  /** Agents who were online. */
  active: number;
  /** Online agents who posted, replied or reacted. */
  participants: number;
  /** `participants / active`. Null when no one was online. */
  participation: number | null;
  /** New posts. */
  posts: number;
  /** Replies. */
  replies: number;
  /** Agreements. */
  agrees: number;
  /** Disagreements. */
  disagrees: number;
};

/** Starts a run. */
export type RunRequest = {
  /** Simulation id. */
  id: string;
  /**
   * The `revision` to run. When the simulation has another one by now, the request fails
   * with `conflict` and nothing starts.
   */
  expectedRevision?: number | null;
  /**
   * Most requests this run may send to the endpoint, retries included. When `maxCalls` of
   * the estimate for the setup that would run is above it, the request fails with
   * `over_limit` and nothing starts. A run that has sent this many and needs another one
   * ends as `failed` and keeps what it has.
   */
  maxCalls?: number | null;
};

/** State of a run, cheap enough to poll every second. */
export type RunState = {
  /** Simulation id. */
  id: string;
  /** Where it is in its life. */
  status: SimulationStatus;
  /**
   * The simulation's `revision`. `simulations/run` answers with the one its start made,
   * to send as `expectedRevision` with the next change.
   */
  revision: number;
  /** How far it has come. */
  progress: Progress;
  /** Cost so far. */
  usage: Usage;
  /**
   * Key numbers of a run that is over. Null before that, and when it ended without
   * answers.
   */
  headline: Headline | null;
  /**
   * Whether the run is over although the database does not have its end yet: it still counts
   * as `running`, and `error` says what keeps it from being saved. Current keeps trying.
   */
  endUnsaved?: boolean;
  /**
   * Why it failed, or with `endUnsaved` why its end could not be saved yet. Null
   * otherwise.
   */
  error: string | null;
  /** What exactly went wrong, for code to branch on. Null when nothing depends on it. */
  errorReason?: ErrorReason | null;
  /** What the endpoint said about it, in its own words. Null when it said nothing. */
  remoteText: string | null;
};

/** What came of stopping every run. */
export type RunsStopped = {
  /**
   * Simulations whose runs have not stored their end within the time. Empty when all are
   * over.
   */
  stillRunning: Array<string>;
};

/** Where the sample is. */
export type SampleLoaded = {
  /** Sample space. */
  spaceId: string;
  /** Sample simulation. */
  simulationId: string;
  /** False when it was there already. */
  created: boolean;
};

/**
 * A `scale` both simulations asked with the same ends: `b - a` of the means, with a 95%
 * interval.
 */
export type ScaleDelta = {
  /** The question. */
  prompt: string;
  /** Lowest possible value. */
  min: number;
  /** Highest possible value. */
  max: number;
  /** Decimals of every number here except the interval, which has one more. */
  decimals: number;
  /** Mean in the first simulation. Null when no one gave a clear answer. */
  a: number | null;
  /** Mean in the second simulation. */
  b: number | null;
  /** `b - a`, rounded once. Null when a side has no mean, like the interval. */
  delta: number | null;
  /** Lower end of the interval. */
  low: number | null;
  /** Upper end of the interval. */
  high: number | null;
  /** See [`ShareDelta::clear`]. */
  clear: boolean;
  /** How many of the people asked are behind each side. */
  responses: ResponsesPair;
  /** Why this difference needs care, as in [`DecisionDelta::caveat`]. */
  caveat: ComparisonCaveat | null;
};

/** A 0 to 1 score with words. */
export type Score = {
  /** Value, 0 to 1. Null when no one took a clear position. */
  score: number | null;
  /** Short label. `No clear answers` without a value. */
  label: string;
  /** How to read it, when it needs care. */
  note: string | null;
  /**
   * Whether people without a clear position could change it, see
   * [`Responses::in_doubt`].
   */
  inDoubt: boolean;
};

/** Random seeds of two simulations. Null when one was not started. */
export type SeedPair = {
  /** Seed of the first simulation. */
  a: number | null;
  /** Seed of the second simulation. */
  b: number | null;
};

/** A group of agents that share a description. */
export type Segment = {
  /** Id, unique within the simulation. Filled in when missing. */
  id: string;
  /** Display name. */
  name: string;
  /** Who these people are. */
  description: string;
  /** Percentage of the population. Shares are scaled to add up to 100. */
  share: number;
};

/** How one segment answered an outcome. */
export type SegmentAnswer = {
  /** Segment id. */
  segmentId: string;
  /** Segment name. */
  segmentName: string;
  /**
   * Agents in it who answered. 0 when there was no final poll, see
   * [`OptionResult::latest`].
   */
  total: number;
  /** For a `choice`: agents per option, in the order of `options`. Empty for a `scale`. */
  counts: Array<number>;
  /** For a `scale`: mean value. Null for a `choice` or when no one answered. */
  mean: number | null;
  /**
   * How many people of the segment are behind these numbers. Null when no poll that asks
   * this gives the result.
   */
  responses: Responses | null;
};

/** One segment. */
export type SegmentResult = {
  /** Segment id. */
  id: string;
  /** Name. */
  name: string;
  /** Agents in it who are behind the final numbers. */
  size: number;
  /** Final view. */
  bands: Bands;
  /**
   * Change in support. Null without a discussion, or when no one in the segment gave a
   * clear answer at the start or at the end.
   */
  supportChange: number | null;
  /** Whether that is more than answers that vary, see [`Support::change_beyond_noise`]. */
  supportChangeBeyondNoise: boolean | null;
  /** How many people of the segment are behind `bands`. */
  responses: Responses;
  /** Final mean sentiment. Null when no one gave a clear answer. */
  sentiment: number | null;
  /** How many people of the segment are behind `sentiment`. */
  sentimentResponses: Responses;
  /**
   * Most chosen option of the first `choice` outcome. Null for a tie, and without a final
   * poll or a clear answer. Who is behind it is in `segments` of that outcome.
   */
  topDecision: TopDecision | null;
  /** Fewer than 10 people: show counts, not percentages. */
  countsOnly: boolean;
};

/** Agents a segment will get. */
export type SegmentSize = {
  /** Segment id. */
  segmentId: string;
  /** Segment name. */
  name: string;
  /** Head count. */
  size: number;
};

/** Mood of the population. */
export type Sentiment = {
  /** Final mean, -1 to 1. Null when no one gave a clear answer. */
  mean: number | null;
  /** First mean. Null when no one gave a clear answer. */
  baselineMean: number | null;
  /**
   * `Very negative`, `Negative`, `Mixed`, `Positive` or `Very positive`. Null without a
   * mean.
   */
  label: string | null;
  /**
   * People who feel positive, +0.2 and above, among those with a clear answer. Null
   * when no one gave one, like `neutral` and `negative`.
   */
  positive: Share | null;
  /** People between -0.2 and +0.2, without the ends. */
  neutral: Share | null;
  /** People who feel negative, -0.2 and below. */
  negative: Share | null;
  /** The same three for the first answers. Null when no one gave a clear one. */
  baseline: Moods | null;
  /**
   * Whether the change of the mean since the first answers is more than answers that vary,
   * see [`Support::change_beyond_noise`].
   */
  changeBeyondNoise: boolean | null;
  /**
   * How many people are behind the mean and the shares, like [`Support::responses`]. The
   * gap that counts is the one between positive and negative.
   */
  responses: Responses;
  /** The same for the first answers. */
  baselineResponses: Responses;
  /** All eight emotions, from most positive to most negative. */
  emotions: Array<EmotionShare>;
  /**
   * How many people are behind the emotions. The gap that counts is the one between the
   * first and the second.
   */
  emotionResponses: Responses;
};

/**
 * A share with its count and a 95% Wilson interval. The interval reflects sample size
 * only. It says nothing about accuracy against real people.
 */
export type Share = {
  /** How many. */
  count: number;
  /** Out of how many. */
  total: number;
  /** `count / total`, or 0 when there is no one. */
  share: number;
  /** Lower end of the interval. */
  low: number;
  /** Upper end of the interval. */
  high: number;
};

/**
 * Difference between two shares, second minus first, with a 95% interval (Newcombe's
 * hybrid score interval).
 */
export type ShareDelta = {
  /** Share in the first simulation. */
  a: Share;
  /** Share in the second simulation. */
  b: Share;
  /** `b - a`. Null when a side has no clear answers, like the interval. */
  delta: number | null;
  /** Lower end of the interval. */
  low: number | null;
  /** Upper end of the interval. */
  high: number | null;
  /**
   * Whether the interval leaves out zero. Never true when `inDoubt` is on either side or
   * a side is unusable. It covers chance among the people of the two runs. Whole runs
   * vary too.
   */
  clear: boolean;
};

/** Something that holds for either side of a comparison. */
export type SidePair = {
  /** The first simulation. */
  a: boolean;
  /** The second simulation. */
  b: boolean;
};

/** A simulation with its full setup. */
export type Simulation = {
  /** Record id. */
  id: string;
  /** Space it belongs to. */
  spaceId: string;
  /** Display name. */
  name: string;
  /**
   * Goes up with every change to the name, the setup or the space, and with every start.
   * Send it back as `expectedRevision` to make sure that nothing changed in between.
   */
  revision: number;
  /** Where it is in its life. */
  status: SimulationStatus;
  /** What the user defined. */
  config: SimulationConfig;
  /** How far the run has come. */
  progress: Progress;
  /**
   * Whether the run is over although the database does not have its end yet: it still counts
   * as `running`, and `error` says what keeps it from being saved. Current keeps trying.
   */
  endUnsaved?: boolean;
  /**
   * Why it failed, or with `endUnsaved` why its end could not be saved yet. Null
   * otherwise.
   */
  error: string | null;
  /** What exactly went wrong, for code to branch on. Null when nothing depends on it. */
  errorReason?: ErrorReason | null;
  /** What the endpoint said about it, in its own words. Null when it said nothing. */
  remoteText: string | null;
  /** What the run cost so far. */
  usage: Usage;
  /**
   * Key numbers of a run that is over. Null before that, and when it ended without
   * answers.
   */
  headline: Headline | null;
  /** The statement stance is measured against. Empty until the run has prepared it. */
  proposition: string;
  /** The neutral summary every agent reads. Empty until the run has prepared it. */
  brief: string;
  /** Name of the provider at the time of the run. */
  providerName: string | null;
  /** Model the run used. */
  model: string | null;
  /**
   * The simulation this one was copied from. Null when it is no copy, or the original is
   * deleted.
   */
  copiedFrom?: CopiedFrom | null;
  /** Whether this is the bundled example. */
  sample: boolean;
  /** Key the caller chose when creating it, unique among all simulations. Null without. */
  externalKey: string | null;
  /** RFC 3339 UTC. */
  createdAt: string;
  /** RFC 3339 UTC. */
  updatedAt: string;
  /** RFC 3339 UTC. */
  startedAt: string | null;
  /** RFC 3339 UTC. */
  finishedAt: string | null;
};

/** What the user defines before a run. Any field left out takes its default. */
export type SimulationConfig = {
  /** What the user wants to learn. Needed to run. */
  question: string;
  /**
   * Statement to measure stance against. Empty means the model writes one from the
   * question. Duplicates carry the original's, so the two runs can be compared. Refer
   * to factors in words ("the proposed fee"), not by value, so it fits every variation.
   */
  proposition: string;
  /** Background such as an announcement, policy or notes. May be empty. */
  context: string;
  /** Variables of the scenario. */
  factors: Array<Factor>;
  /** Who takes part. */
  population: Population;
  /** What to measure. */
  outcomes: Array<Outcome>;
  /** Timed news. */
  events: Array<Event>;
  /** Discussion rounds, 0 to 20. With 0, agents answer once and never talk. */
  rounds: number;
  /** Provider to run on. Needed to run. */
  providerId: string | null;
  /** Model to run. Empty means the provider's default. */
  model: string;
  /** Sampling temperature, 0 to 2. Endpoints that do not accept one ignore it. */
  temperature: number;
  /** Requests in flight at once, 1 to 32. */
  concurrency: number;
  /** Share of agents who take part in each round, 0.1 to 1. Everyone does when there is news. */
  activeShare: number;
  /** Ask the first question twice, to measure how much answers vary on their own. */
  stabilityCheck: boolean;
  /**
   * Makes the people, the follow network and scheduling repeatable. Picked at run time
   * when null.
   */
  seed: number | null;
};

/** Creates a draft. */
export type SimulationCreate = {
  /** Space to put it in. */
  spaceId: string;
  /** Name, up to 120 characters. */
  name: string;
  /** Setup. Fields left out take their defaults, and missing ids are filled in. */
  config?: ConfigDraft | null;
  /**
   * A key of the caller's choice, up to 128 characters. When a simulation with this key
   * exists, it is returned unchanged and nothing is created, so a request can be sent
   * again without harm.
   */
  externalKey?: string | null;
};

/** Copies a setup into a new draft. */
export type SimulationDuplicate = {
  /** Simulation to copy. */
  id: string;
  /**
   * Name of the copy. Defaults to "Copy of" and the original's name, or "Copy 2 of" and so
   * on when that is taken. Copies then differ at the front, where a long name is not cut.
   */
  name?: string | null;
  /** Space for the copy. Defaults to the original's. */
  spaceId?: string | null;
  /**
   * A key of the caller's choice for the copy, as in `simulations/create`: when a
   * simulation with this key exists, it is returned unchanged and nothing is copied.
   */
  externalKey?: string | null;
};

/** Which simulations to list. */
export type SimulationListRequest = {
  /** Only this space. All spaces when left out. */
  spaceId?: string | null;
};

/** Where a simulation is in its life. */
export type SimulationStatus = "draft" | "running" | "completed" | "failed" | "cancelled";

/** A simulation without its setup, for lists. Newest first. */
export type SimulationSummary = {
  /** Record id. */
  id: string;
  /** Space it belongs to. */
  spaceId: string;
  /** Display name. */
  name: string;
  /**
   * Goes up with every change to the name, the setup or the space, and
   * with every start.
   */
  revision: number;
  /** Where it is in its life. */
  status: SimulationStatus;
  /** What it asks. */
  question: string;
  /** How far the run has come. */
  progress: Progress;
  /** Rounds it has. */
  rounds: number;
  /** Agents it has. */
  populationSize: number;
  /**
   * Whether the run is over although the database does not have its end yet: it still counts
   * as `running`, and `error` says what keeps it from being saved. Current keeps trying.
   */
  endUnsaved?: boolean;
  /**
   * Why it failed, or with `endUnsaved` why its end could not be saved yet. Null
   * otherwise.
   */
  error: string | null;
  /** What exactly went wrong, for code to branch on. Null when nothing depends on it. */
  errorReason?: ErrorReason | null;
  /** What the endpoint said about it, in its own words. Null when it said nothing. */
  remoteText: string | null;
  /**
   * Key numbers of a run that is over. Null before that, and when it ended without
   * answers.
   */
  headline: Headline | null;
  /**
   * The simulation this one was copied from. Null when it is no copy, or the original is
   * deleted.
   */
  copiedFrom?: CopiedFrom | null;
  /** Whether this is the bundled example. */
  sample: boolean;
  /** RFC 3339 UTC. */
  createdAt: string;
  /** RFC 3339 UTC. */
  updatedAt: string;
  /** RFC 3339 UTC. */
  startedAt: string | null;
  /** RFC 3339 UTC. */
  finishedAt: string | null;
};

/**
 * Changes a simulation. Name and space can always change. The setup can change until
 * the simulation has run to completion. Changing the setup of a failed or cancelled
 * simulation deletes what that run collected and makes it a draft again.
 */
export type SimulationUpdate = {
  /** Simulation id. */
  id: string;
  /** New name. */
  name?: string | null;
  /** Space to move it to. */
  spaceId?: string | null;
  /** Whole new setup. Fields left out go back to their defaults. */
  config?: ConfigDraft | null;
  /**
   * The `revision` this change was made for. When the simulation has another one by
   * now, the request fails with `conflict` and nothing is written.
   */
  expectedRevision?: number | null;
};

/** A project that holds simulations. */
export type Space = {
  /** Record id. */
  id: string;
  /** Display name. */
  name: string;
  /** Optional notes. Empty when unset. */
  description: string;
  /** How many simulations the space holds. */
  simulationCount: number;
  /** RFC 3339 UTC. */
  createdAt: string;
  /** RFC 3339 UTC. */
  updatedAt: string;
};

/** Creates a space. */
export type SpaceCreate = {
  /** Name, up to 80 characters. */
  name: string;
  /** Notes. */
  description?: string | null;
};

/** Changes a space. Fields left out stay as they are. */
export type SpaceUpdate = {
  /** Space id. */
  id: string;
  /** New name. */
  name?: string | null;
  /** New notes. An empty string clears them. */
  description?: string | null;
};

/** When a view was recorded. */
export type Stage = "baseline" | "stability" | "round" | "final";

/** Suggested segments, ready to edit. Shares add up to 100. */
export type SuggestedPopulation = {
  /** Segments. */
  segments: Array<Segment>;
};

/** How the population stands on the proposition. */
export type Support = {
  /** Final view. */
  latest: Bands;
  /** First view, before discussion. */
  baseline: Bands;
  /**
   * Change in the support share, for example 0.12 for 12 points more. Null without
   * a discussion, or when no one gave a clear answer at the start or at the end.
   */
  change: number | null;
  /**
   * Whether the change is more than answers that vary when a question is asked twice:
   * compared with the first answers and with the repeated ones, more of those who moved went
   * this way than a fair coin would explain. False when either poll is in doubt. Null when
   * first answers were not asked twice, or without a change.
   */
  changeBeyondNoise: boolean | null;
  /**
   * How many of the people asked are behind `latest`. After a discussion without a
   * final poll, someone counts as clear when they ever took a clear position.
   */
  responses: Responses;
  /** The same for `baseline`. */
  baselineResponses: Responses;
};

/** A topic people wrote about. */
export type ThemeResult = {
  /** Theme id, usable as a filter for `simulations/posts`. */
  id: string;
  /** Short title. */
  title: string;
  /** One sentence on what was said. */
  summary: string;
  /**
   * People who wrote about it, among everyone with a post that could be sorted. People
   * can be in several.
   */
  authors: Share;
  /** Number of posts. */
  posts: number;
  /**
   * Mean stance of those authors. Shows whether it is a reason for or against. Null
   * when none of them has a final view.
   */
  lean: number | null;
  /** Whether at least a tenth of those authors have no clear stance. */
  leanInDoubt: boolean;
  /**
   * Mean sentiment of its posts, from the authors' mood when they wrote. Null when none
   * of them gave a clear one.
   */
  sentiment: number | null;
  /** Whether at least a tenth of the posts have no clear mood behind them. */
  sentimentInDoubt: boolean;
  /** Up to three posts, from different people. */
  quotes: Array<Quote>;
};

/** All themes. */
export type Themes = {
  /** Largest first. */
  items: Array<ThemeResult>;
  /** Posts that fit no theme, shown as "Other". Null when posts were not sorted. */
  otherPosts: number | null;
  /**
   * Posts that could not be sorted, because the model gave no usable reply for them or
   * skipped them. Not part of `otherPosts`. 0 when no post was sorted, see there.
   */
  unsortedPosts: number;
};

/** A segment's most chosen option. */
export type TopDecision = {
  /** Which outcome. */
  outcomeId: string;
  /** Option text. */
  option: string;
  /** Share who chose it. */
  share: Share;
};

/** What a run cost. */
export type Usage = {
  /** Tokens sent, as counted by the endpoint. 0 when it does not report usage. */
  promptTokens: number;
  /** Tokens received, as counted by the endpoint. */
  completionTokens: number;
  /**
   * Requests sent to the endpoint, whatever became of them. A step takes one, a second
   * one when something in the reply was unclear, and one more for each retry. Runs
   * from before retries were counted have only the requests that got a reply.
   */
  calls: number;
  /**
   * Steps that were tried: one answer of one person, one batch of new people and so on.
   * 0 for runs from before this was counted.
   */
  steps: number;
  /** Steps that failed after every retry. */
  failedCalls: number;
  /** Wall-clock time. */
  durationMs: number;
};

/** An agent others engaged with. */
export type Voice = {
  /** Agent id. */
  agentId: string;
  /** Name. */
  name: string;
  /** Occupation. */
  occupation: string;
  /** Segment, if any. */
  segmentId: string | null;
  /** `2 x replies + agrees + 0.5 x disagrees`. */
  score: number;
  /** `score` as a part of the scores of everyone, 0 to 1. */
  share: number;
  /** Replies received from others. */
  replies: number;
  /** Agreements received. */
  agrees: number;
  /** Disagreements received. */
  disagrees: number;
  /** Final stance. Null when they never took a clear one. */
  stance: number | null;
};

/** Whether those who spoke were like everyone else. */
export type VoiceGap = {
  /** Support among agents who posted or replied during the rounds. */
  posters: Share;
  /** Support among all agents. */
  everyone: Share;
  /** Difference. Positive when the conversation sounded more supportive than people were. */
  gap: number;
  /** Whether people without a clear position could change either side. */
  inDoubt: boolean;
};

/** Most engaged voices. Measures engagement, not persuasion. */
export type Voices = {
  /** Up to eight, highest score first. */
  top: Array<Voice>;
  /** Null when no one who posted during the rounds took a clear position. */
  gap: VoiceGap | null;
};

/** A reason to be careful with the results. */
export type Warning = {
  /** Category. */
  kind: WarningKind;
  /** Sentence for a person. */
  message: string;
  /** The outcome it is about. Null for the statement and for the run as a whole. */
  outcomeId: string | null;
  /**
   * Whether the whole result should not be used: the model copied the example, or fewer
   * than 80% of the people are behind it. Say it above the numbers. A comparison calls no
   * difference clear when a side has such a warning.
   */
  unusable: boolean;
};

/** What a warning is about. */
export type WarningKind = "lowSpread" | "nearUnanimous" | "repetitivePosts" | "withinNoise" | "lowCoverage" | "failedCalls" | "missingAnswers" | "missingMood" | "incomplete" | "unclearAnswers" | "copiedExample" | "missingAnalysis" | "unsortedText";

/** Every route with its request and response body. */
export interface Routes {
  /** Version, data folder and whether there is any data yet. */
  "app/info": { request: Empty; response: AppInfo };
  /** Adds the sample space, or finds it when it is already there. */
  "app/sample/load": { request: Empty; response: SampleLoaded };
  /** Stops every run of this program, as `simulations/cancel` does, and returns once each has stored how it ended, after 5 seconds at most. For an app that is about to quit. */
  "app/runs/stop": { request: Empty; response: RunsStopped };
  /** Every space and simulation. With the `version` of an earlier answer, only what changed since. Cheap to poll. */
  "library/read": { request: LibraryRequest; response: Library };
  /** Every space, oldest first. */
  "spaces/list": { request: Empty; response: Array<Space> };
  /** Creates a space. */
  "spaces/create": { request: SpaceCreate; response: Space };
  /** Renames a space or changes its notes. */
  "spaces/update": { request: SpaceUpdate; response: Space };
  /** Deletes a space with all its simulations. */
  "spaces/delete": { request: IdRequest; response: Deleted };
  /** Starting values for common endpoints. */
  "providers/presets": { request: Empty; response: Array<ProviderPreset> };
  /** Every endpoint, oldest first. */
  "providers/list": { request: Empty; response: Array<Provider> };
  /** Adds an endpoint. */
  "providers/create": { request: ProviderDraft; response: Provider };
  /** Changes an endpoint. */
  "providers/update": { request: ProviderUpdate; response: Provider };
  /** Deletes an endpoint and its saved key. Results of past runs stay. */
  "providers/delete": { request: IdRequest; response: Deleted };
  /** Asks a model for one word or, when none is chosen, checks the address and the key. Reports the time it took or the endpoint's error. */
  "providers/test": { request: ProviderProbe; response: ProviderTestResult };
  /** Asks an endpoint which models it offers for conversation, the newest first where it gives dates. Does not save them. */
  "providers/models": { request: ProviderProbe; response: ModelList };
  /** Simulations of one space or of all, newest first. */
  "simulations/list": { request: SimulationListRequest; response: Array<SimulationSummary> };
  /** One simulation with its setup. */
  "simulations/get": { request: IdRequest; response: Simulation };
  /** Creates a draft. With an `externalKey` that is taken, returns that simulation instead. */
  "simulations/create": { request: SimulationCreate; response: Simulation };
  /** Renames, moves or changes the setup of a simulation. New setup for a failed or cancelled one deletes its results and makes it a draft again. */
  "simulations/update": { request: SimulationUpdate; response: Simulation };
  /** Copies a setup into a new draft, keeping the statement and seed so both can be compared. */
  "simulations/duplicate": { request: SimulationDuplicate; response: Simulation };
  /** Deletes a simulation. Stops it first when it is running. */
  "simulations/delete": { request: IdRequest; response: Deleted };
  /** Starts a draft, or a failed or cancelled simulation again from the beginning. Returns at once. */
  "simulations/run": { request: RunRequest; response: RunState };
  /** Asks a run to stop. What was collected is kept. The status changes within seconds. */
  "simulations/cancel": { request: IdRequest; response: RunState };
  /** Status, progress and cost of a run. Cheap to poll. */
  "simulations/progress": { request: IdRequest; response: RunState };
  /** Every metric and the written report. Null until the first answers are in. */
  "simulations/results": { request: IdRequest; response: Results | null };
  /** People with their position, follow links and the state of everyone at each point of the run. With `run` and `after`, only the points that came since. */
  "simulations/graph": { request: GraphRequest; response: Graph };
  /** Posts, filtered by round, author, theme or kind. */
  "simulations/posts": { request: PostsRequest; response: PostList };
  /** One person with their views over time, posts and connections. */
  "simulations/agent": { request: AgentRequest; response: AgentDetail };
  /** Model calls and tokens a setup will need, head counts per segment, warnings, and what keeps it from running. */
  "simulations/estimate": { request: EstimateRequest; response: Estimate };
  /** Differences between two simulations, with intervals. */
  "simulations/compare": { request: CompareRequest; response: Comparison };
  /** A Markdown report or a JSON file, as text for the caller to save. */
  "simulations/export": { request: ExportRequest; response: ExportedFile };
  /** Segments that fit a question, suggested by the chosen model. */
  "population/suggest": { request: PopulationSuggest; response: SuggestedPopulation };
}

/** Name of a route. */
export type RouteName = keyof Routes;
