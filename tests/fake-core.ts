/**
 * Stands in for the core in tests of the interface: the routes the sidebar, the setup and the settings use,
 * kept in memory. Its sample has a simulation in every state. A page that asks for more is told there is no
 * such route. It keeps the engine's rules, from `setup-rules.ts`, and says its sentences, from `engine-sentences.ts`.
 * `.live/rules.test.tsx` asks the same of the real core and of this one, and compares.
 */
import { LIMITS } from "../src/api/limits";
import type { Transport } from "../src/api/client";
import type {
  ApiError,
  ConfigDraft,
  ErrorReason,
  Estimate,
  FieldError,
  HeldBack,
  Progress,
  Provider,
  ProviderDraft,
  ProviderPreset,
  ProviderProbe,
  ProviderWarning,
  RouteName,
  Routes,
  RunState,
  Simulation,
  SimulationConfig,
  SimulationStatus,
  SimulationSummary,
  Space,
  Usage,
} from "../src/api/types";
import { copies, endpoint as endpointWords, failures, fill, refusals } from "./engine-sentences";
import { ENDPOINT_NAME, carryOver, estimateOf, isKey, missing, type Origin, originOf, outOfRange, statementWarnings, tidy } from "./setup-rules";

type Answers = { [R in RouteName]?: (body: Routes[R]["request"]) => unknown };

const now = "2026-01-05T09:00:00Z";

/** What the bridge rejects with. */
const fail = (error: Pick<ApiError, "code" | "message"> & Partial<ApiError>): never => {
  throw new Error(JSON.stringify({ fields: [], remoteText: null, reason: null, host: null, heldBack: null, ...error }));
};
const conflict = (message: string, reason?: ErrorReason): never => fail({ code: "conflict", message, reason });
/** Refuses what was sent when something is wrong with it, with every problem at its input. */
const refuse = (fields: FieldError[], held: Pick<ApiError, "host" | "heldBack"> = {}): void => {
  const [first, ...rest] = fields;
  if (!first) return;
  const more = fill(refusals.moreFields, first.message, rest.length, rest.length === 1 ? "field needs" : "fields need");
  const reason = fields.find((field) => field.reason)?.reason;
  fail({ code: "invalid", message: rest.length > 0 ? more : first.message, fields, reason, ...held });
};
/** A name without spaces around it, which has to be there and to be short enough. */
const named = (name: string, max: number): string => {
  const kept = name.trim();
  if (!kept) refuse([{ field: "name", message: refusals.name, reason: null }]);
  if ([...kept].length > max) refuse([{ field: "name", message: fill(refusals.nameTooLong, max), reason: null }]);
  return kept;
};
/** The quoted text ends the sentence, whose full stop a mark of its own replaces. */
const quotedLast = (text: string): string => `“${text}”${/[?!.]$/.test(text) ? "" : "."}`;

const progress = (status: SimulationStatus, round: number, totalRounds: number): Progress => ({
  phase: status === "draft" ? "idle" : status === "running" ? "rounds" : "done",
  round,
  totalRounds,
  stepDone: 0,
  stepTotal: 0,
  fraction: totalRounds === 0 ? 0 : round / totalRounds,
  message: `Round ${round} of ${totalRounds}`,
});

/** A space with this name cannot be created, to see how the app reports a failure. */
export const UNSAVABLE = "Unsavable";

/** An endpoint at this address refuses its key. */
export const REFUSED = "https://refused.example.com/v1";
/** An endpoint at this address lists its models to anyone, so a test without a model says nothing about the key. */
export const OPEN_LIST = "https://open.example.com/v1";
/** An endpoint at this address does not list its models. */
export const UNLISTED = "https://unlisted.example.com/v1";
/** A run on this model has its key rejected, whatever the endpoint. `.live/endpoint.mjs` does the same. */
export const REFUSED_MODEL = "refused";
/** Nothing answers at this address, on any computer. */
export const CLOSED = "http://127.0.0.1:9/v1";
/** An endpoint at this address is reached without encryption. */
export const PLAIN = "http://models.example.com:8000/v1";
/** The endpoint of a run with this question was deleted elsewhere, which the app has not heard of yet. */
export const UNRUNNABLE = "Unrunnable";

/** What a run of this question takes cannot be worked out, though nothing in the form is wrong. */
export const UNPRICED = "Unpriced";

/** While a simulation with this in its question is open, an agent changes it before the app next saves it. */
export const CONTESTED = "Contested";
/** The same, but between the app saving the simulation and running it. */
export const RACED = "Raced";
/** The same, but the agent runs it, stops that run and leaves the setup as it is. */
export const RUN_ELSEWHERE = "Run elsewhere";
/** The same, but that run finished, which fixes the setup. */
export const FINISHED_ELSEWHERE = "Finished elsewhere";
/** The same, but that run is still going, which fixes the setup too. */
export const RUNNING_ELSEWHERE = "Running elsewhere";
/** How far the agent's run is by the time the app hears of it, by the mark. */
const RUNS_ELSEWHERE: Record<string, SimulationStatus | undefined> = {
  [RUN_ELSEWHERE]: "cancelled",
  [FINISHED_ELSEWHERE]: "completed",
  [RUNNING_ELSEWHERE]: "running",
};
/** What the agent makes of such a question. */
export const AGENT_QUESTION = "What does the agent want to know?";

/** What the fake takes for something that may be a key. */
const MAYBE_KEY = /[0-9a-f]{32}/;

/** What an endpoint at `REFUSED` says itself. */
export const REMOTE = "Incorrect API key provided. You can find your key in the dashboard.";

/** What the core makes of that. */
export const KEY_REFUSED = fill(failures.key, 401);
/** What it says when it cannot write. */
export const NOT_WRITTEN = refusals.diskFull;
/** Where the core keeps its data unless told otherwise. */
export const USUAL_FOLDER = "/home/me/.local/share/current";

/** What the core starts with. */
export interface Scenario {
  /** How many endpoints there are, up to 3. */
  endpoints?: number;
  /** Whether the sample's spaces are there from the start. */
  library?: boolean;
  /** Setups saved as drafts in the sample's first space, by name, for what is slow to type and not what a test is about. */
  drafts?: Record<string, ConfigDraft>;
  /** Ids of spaces that a fake on top of this one keeps, where simulations can be made too. */
  otherSpaces?: string[];
  /** Its data folder, when that is not the usual one. */
  dataDir?: string;
  /** The highest temperature it takes, for a core with another limit than the app shows. */
  maxTemperature?: number;
  /** How long it takes to answer on a route, in milliseconds. */
  delays?: { [R in RouteName]?: number };
}

/** The host of an address, with its port unless that is the usual one. */
const hostOf = (url: string): string => {
  const [, scheme, host = ""] = /^(https?):\/\/([^/]+)/i.exec(url) ?? [];
  return host.toLowerCase().replace(scheme?.toLowerCase() === "https" ? /:443$/ : /:80$/, "");
};
const isLoopback = (host: string): boolean => /^(localhost|127\.[\d.]+|\[::1\])(:\d+)?$/.test(host);
/** Whether others on the way can read what is sent to an address. */
const isOpen = (url: string): boolean => /^http:/i.test(url) && !isLoopback(hostOf(url));
/** An address as the core names it to be confirmed. An open one has its scheme, so that nobody confirms it for the encrypted one. */
const placeOf = (url: string): string => `${isOpen(url) ? "http://" : ""}${hostOf(url)}`;
const nameOf = (url: string): string => hostOf(url).replace(/:\d+$/, "");
const portOf = (url: string): string => /:(\d+)$/.exec(hostOf(url))?.[1] ?? (/^https:/i.test(url) ? "443" : "80");
/** Whether what was saved for one address may go to another without a question: to the same place, or to the same server once it has encryption. */
const covers = (old: string, next: string): boolean =>
  nameOf(old) === nameOf(next) && (portOf(old) === portOf(next) || hostOf(old) === hostOf(next)) && (!isOpen(next) || isOpen(old));
/** What is held back, as the sentence about lost encryption names it. */
const UNENCRYPTED: Record<HeldBack, [what: string, they: string]> = {
  key: ["key", "it"],
  headers: ["header values", "they"],
  both: ["key and header values", "they"],
};
/** Headers that never carry a secret. */
const PUBLIC_HEADERS = ["anthropic-beta", "anthropic-version", "http-referer", "openai-organization", "openai-project", "user-agent", "x-title"];

const noUsage: Usage = { calls: 0, failedCalls: 0, steps: 0, promptTokens: 0, completionTokens: 0, durationMs: 0 };

const preset = (id: string, name: string, baseUrl: string, env: string | null, url: string): ProviderPreset => ({
  id,
  name,
  kind: id === "anthropic" ? "anthropic" : "openai",
  baseUrl,
  local: baseUrl.startsWith("http://localhost"),
  needsKey: env !== null,
  apiKeyEnv: env,
  url: url || null,
});
const presets: ProviderPreset[] = [
  preset("openai", "OpenAI", "https://api.openai.com/v1", "OPENAI_API_KEY", "https://platform.openai.com/api-keys"),
  preset("anthropic", "Anthropic", "https://api.anthropic.com", "ANTHROPIC_API_KEY", "https://platform.claude.com/settings/keys"),
  preset("ollama", "Ollama", "http://localhost:11434/v1", null, "https://ollama.com/download"),
  preset("custom", "Custom endpoint", "", null, ""),
];

const defaults: SimulationConfig = {
  question: "",
  proposition: "",
  context: "",
  factors: [],
  population: { size: 24, segments: [] },
  outcomes: [],
  rounds: 6,
  events: [],
  providerId: null,
  model: "",
  temperature: 0.8,
  concurrency: 4,
  activeShare: 0.6,
  stabilityCheck: true,
  seed: null,
};

/** What a simulation has of a run before there is one. */
const NO_RUN = {
  status: "draft",
  endUnsaved: false,
  error: null,
  errorReason: null,
  remoteText: null,
  usage: noUsage,
  headline: null,
  proposition: "",
  brief: "",
  providerName: null,
  model: null,
  startedAt: null,
  finishedAt: null,
} as const;

const questions: Record<string, string> = {
  "Raise the monthly plan to $49": "Will customers stay if the monthly plan goes from $39 to $49?",
  "Night buses every 20 minutes": "Would you leave the car at home if night buses ran every 20 minutes?",
};

/** What an endpoint sends that no answer of the core shows. */
interface Secrets {
  key: string | null;
  headers: Record<string, string>;
}

/** A name for a copy that no simulation has. A copy of a copy is named after the first original. */
export function copyName(name: string, taken: string[]): string {
  const original = /^Copy \d*\s*of (.*)$/s.exec(name)?.[1] ?? name;
  for (let number = 1; ; number++) {
    const called = number === 1 ? fill(copies.first, original) : fill(copies.next, number, original);
    const cut = [...called].slice(0, LIMITS.simulationName).join("").trimEnd();
    if (!taken.includes(cut)) return cut;
  }
}

export function fakeCore({
  endpoints = 0,
  library = false,
  otherSpaces = [],
  drafts: saved = {},
  dataDir = USUAL_FOLDER,
  maxTemperature,
  delays = {},
}: Scenario = {}): Transport {
  let spaces: Space[] = [];
  let simulations: Simulation[] = [];
  let providers: Provider[] = [];
  let created = 0;
  const nextId = (): string => `id-${++created}`;
  /** Where each simulation's statement comes from. */
  const origins = new Map<string, Origin>();
  /** What each copy was copied from, by id. */
  const originals = new Map<string, string>();
  const secrets = new WeakMap<Provider, Secrets>();
  /** The settings of endpoints that passed a test, and when. */
  const proven = new Map<string, string>();
  let runs = 0;
  /** When the next run starts, a minute after the one before. */
  const nextStart = (): string => new Date(Date.parse(now) + ++runs * 60_000).toISOString().replace(".000", "");

  const space = (name: string): Space => {
    const made = { id: nextId(), name, description: "", simulationCount: 0, createdAt: now, updatedAt: now };
    spaces = [...spaces, made];
    return made;
  };
  const simulation = (
    spaceId: string,
    name: string,
    status: SimulationStatus,
    round: number,
    config: ConfigDraft,
  ): Simulation => {
    const whole = tidy({ ...defaults, question: questions[name] ?? `${name}?`, ...config });
    const startedAt = status === "draft" ? null : nextStart();
    const made: Simulation = {
      id: nextId(),
      spaceId,
      name,
      status,
      config: whole,
      progress: progress(status, round, whole.rounds),
      endUnsaved: false,
      error: status === "failed" ? KEY_REFUSED : null,
      errorReason: status === "failed" ? "key_rejected" : null,
      usage: status === "draft" ? noUsage : { ...noUsage, calls: 24 * (round + 1), steps: 24 * (round + 1), failedCalls: status === "failed" ? 24 : 0 },
      headline: null,
      // A run writes a statement when the person did not.
      proposition: status === "draft" ? "" : whole.proposition || "This change is good for me.",
      brief: "",
      providerName: status === "draft" ? null : "OpenAI",
      model: null,
      sample: false,
      externalKey: null,
      revision: 1,
      remoteText: status === "failed" ? REMOTE : null,
      createdAt: now,
      updatedAt: now,
      startedAt,
      finishedAt: status === "running" ? null : startedAt,
    };
    simulations = [...simulations, made];
    origins.set(made.id, originOf(whole, false));
    return made;
  };
  /** What a simulation was copied from, under the name that has now. */
  const copiedFrom = (id: string): Simulation["copiedFrom"] => {
    const original = simulations.find((one) => one.id === originals.get(id));
    return original ? { id: original.id, name: original.name } : null;
  };
  const shown = (one: Simulation): Simulation => ({ ...one, copiedFrom: copiedFrom(one.id) });
  const summary = ({ config, ...rest }: Simulation): SimulationSummary => ({
    id: rest.id,
    spaceId: rest.spaceId,
    name: rest.name,
    status: rest.status,
    question: config.question,
    progress: rest.progress,
    rounds: config.rounds,
    populationSize: config.population.size,
    endUnsaved: rest.endUnsaved,
    error: rest.error,
    errorReason: rest.errorReason,
    headline: rest.headline,
    copiedFrom: copiedFrom(rest.id),
    sample: rest.sample,
    revision: rest.revision,
    remoteText: rest.remoteText,
    createdAt: rest.createdAt,
    updatedAt: rest.updatedAt,
    startedAt: rest.startedAt,
    finishedAt: rest.finishedAt,
  });
  /** Names the settings of an endpoint that a test counts for. Its models are none of them. */
  const markOf = (one: Provider): string => {
    const { key = null, headers = {} } = secrets.get(one) ?? {};
    const sent = Object.entries(one.headers).map(([header, value]) => [header, headers[header] ?? value]);
    return JSON.stringify([one.kind, one.baseUrl, key, one.apiKeyEnv, sent.sort()]);
  };
  /** The endpoint as tested at that time, or never, with what is still to do for it. */
  const testedAt = (one: Provider, time: string | null): Provider => {
    const missing: Provider["missing"] = [];
    if (time === null) missing.push("test");
    if (!one.defaultModel) missing.push("model");
    const made: Provider = { ...one, testedAt: time, missing };
    secrets.set(made, secrets.get(one) ?? { key: null, headers: {} });
    return made;
  };
  /** An endpoint with a draft put on top. What was saved for one place goes to another only when `sendKeyTo` names it. */
  const provider = (draft: ProviderDraft, before?: Provider, sendKeyTo?: string | null): Provider => {
    const problems: FieldError[] = [];
    const need = (ok: boolean, field: string, message: string, reason: ErrorReason | null = null): void => {
      if (!ok) problems.push({ field, message, reason });
    };
    const name = (draft.name ?? before?.name ?? "").trim();
    const baseUrl = (draft.baseUrl ?? before?.baseUrl ?? "").trim().replace(/\/+$/, "");
    const defaultModel = (draft.defaultModel ?? before?.defaultModel ?? "").trim();
    const models = draft.models ?? before?.models ?? [];
    const timeoutSecs = draft.timeoutSecs ?? before?.timeoutSecs ?? 120;
    const apiKeyEnv = (draft.apiKeyEnv ?? before?.apiKeyEnv ?? "").trim() || null;
    const headers = Object.entries(draft.headers ?? before?.headers ?? {});
    need(!isKey(name), "name", endpointWords.keyAsName, "looks_like_key");
    need(hostOf(baseUrl) !== "", "baseUrl", endpointWords.url);
    need(!isKey(defaultModel), "defaultModel", endpointWords.keyAsModel, "looks_like_key");
    models.forEach((model, i) => need(!isKey(model), `models[${i}]`, endpointWords.keyAsModel, "looks_like_key"));
    need(!headers.some(([header]) => isKey(header)), "headers", endpointWords.keyAsHeader, "looks_like_key");
    need(!isKey(apiKeyEnv), "apiKeyEnv", endpointWords.keyAsVariable, "looks_like_key");
    const old = (before && secrets.get(before)) ?? { key: null, headers: {} };
    const isPublic = (header: string): boolean => PUBLIC_HEADERS.includes(header.toLowerCase());
    const isKept = (value: string): boolean => !draft.headers || value.trim() === "[hidden]";
    const secret = headers.filter(([header]) => !isPublic(header));
    const values: Record<string, string> = {};
    for (const [header, value] of secret) {
      const sends = isKept(value) ? old.headers[header] : value.trim();
      if (sends === undefined) need(false, "headers", fill(endpointWords.headerValue, quotedLast(header)));
      else values[header] = sends;
    }
    need(timeoutSecs >= LIMITS.timeout.min && timeoutSecs <= LIMITS.timeout.max, "timeoutSecs", endpointWords.timeout);
    refuse(problems);

    const keepsKey = draft.apiKey === undefined || draft.apiKey === null;
    const key = keepsKey ? old.key : draft.apiKey?.trim() || null;
    const stored = key !== null;
    const host = hostOf(baseUrl);
    const { sent } = endpointWords;
    const secretHeaders = secret.length > 0;
    const what = stored ? (secretHeaders ? sent.both : sent.key) : secretHeaders ? sent.headers : sent.prompts;
    const keptHeaders = secret.some(([, value]) => isKept(value));
    const heldBack: HeldBack | null = stored && keepsKey ? (keptHeaders ? "both" : "key") : keptHeaders ? "headers" : null;
    const place = placeOf(baseUrl);
    if (before && heldBack && !covers(before.baseUrl, baseUrl) && sendKeyTo?.trim().toLowerCase() !== place) {
      const words = { key: endpointWords.keyHeldBack, headers: endpointWords.headersHeldBack, both: endpointWords.bothHeldBack };
      const moves = fill(words[heldBack], hostOf(before.baseUrl), place) + (isOpen(baseUrl) ? endpointWords.nothingEncrypted : "");
      const loses = isOpen(baseUrl) && !isOpen(before.baseUrl) && nameOf(before.baseUrl) === nameOf(baseUrl);
      const message = loses ? fill(endpointWords.losesEncryption, place, ...UNENCRYPTED[heldBack]) : moves;
      refuse([{ field: "baseUrl", message, reason: "stored_key_new_host" }], { host: place, heldBack });
    }
    const warnings: ProviderWarning[] = [
      ...(baseUrl.startsWith("http:") && !isLoopback(host)
        ? [{ reason: "unencrypted" as const, message: fill(endpointWords.unencrypted, what, host.replace(/:\d+$/, "")) }]
        : []),
      ...([defaultModel, ...models].some((model) => MAYBE_KEY.test(model))
        ? [{ reason: "looks_like_key" as const, message: fill(endpointWords.inTheOpen, endpointWords.modelInTheOpen, endpointWords.harmless) }]
        : []),
    ];
    const made: Provider = {
      id: before?.id ?? nextId(),
      name,
      kind: draft.kind ?? before?.kind ?? "openai",
      baseUrl,
      defaultModel,
      models,
      headers: Object.fromEntries(headers.map(([header, value]) => [header, isPublic(header) ? value : "[hidden]"])),
      apiKeyEnv,
      keySource: stored ? "stored" : "none",
      warning: warnings.map(({ message }) => message).join(" ") || null,
      warnings,
      timeoutSecs,
      createdAt: before?.createdAt ?? now,
      updatedAt: now,
    };
    secrets.set(made, { key, headers: values });
    const mark = markOf(made);
    const stillCounts = before?.testedAt && markOf(before) === mark ? before.testedAt : null;
    return testedAt(made, stillCounts ?? proven.get(mark) ?? null);
  };
  /** Keeps what came of a test, or with `before` that an earlier one still counts: for the settings that were tested, and with the saved endpoint that has them. */
  const keepTest = (tested: Provider, id: string | null | undefined, passed: boolean, before?: string | null): void => {
    const mark = markOf(tested);
    const at = passed ? (before ?? now) : null;
    if (at) proven.set(mark, at);
    else proven.delete(mark);
    providers = providers.map((one) => (one.id === id && markOf(one) === mark ? testedAt(one, at) : one));
  };
  /** The endpoint of each run that is going, as it was when the run started. */
  const runsOn = new Map<string, Provider>();
  /** Keeps what a run that ended says of the endpoint it ran on: a run that got answers counts as a test. */
  const keepRun = (on: Provider | undefined, model: string | null): void => {
    if (!on) return;
    const failure = failureOf(on, false);
    const rejected = model === REFUSED_MODEL || failure?.reason === "key_rejected";
    if (rejected || failure === null) keepTest(on, on.id, !rejected, on.testedAt);
  };
  const found = <T extends { id: string }>(list: T[], id: string, what: string): T =>
    list.find((one) => one.id === id) ??
    fail({ code: "not_found", message: fill(refusals.gone, what) });
  const spaceThere = (id: string): void => {
    if (!otherSpaces.includes(id)) found(spaces, id, "space");
  };
  const probed = ({ id, draft, model, sendKeyTo }: ProviderProbe): Provider => {
    if (isKey(model)) refuse([{ field: "model", message: endpointWords.keyAsModel, reason: "looks_like_key" }]);
    const saved = id ? found(providers, id, "endpoint") : undefined;
    return saved && !draft ? saved : provider(draft ?? {}, saved, sendKeyTo);
  };
  /** Why an endpoint does not do what it is asked, or `null` when it does. One of them only lists no models. */
  const failureOf = ({ baseUrl }: Provider, wantsList: boolean): Pick<ApiError, "message" | "reason" | "remoteText"> | null => {
    if (baseUrl === REFUSED) return { message: KEY_REFUSED, reason: "key_rejected", remoteText: REMOTE };
    if (baseUrl === CLOSED) return { message: fill(failures.unreachable, failures.isItRunning), reason: "endpoint_setup", remoteText: null };
    return baseUrl === UNLISTED && wantsList ? { message: failures.notListed, reason: null, remoteText: null } : null;
  };
  const asked = <T>(from: Provider, answer: T, wantsList = false): T => {
    const failure = failureOf(from, wantsList);
    return failure ? fail({ code: "provider", ...failure }) : answer;
  };
  const runState = ({ id, status, progress: at, usage, headline, endUnsaved, error, errorReason, remoteText, revision }: Simulation): RunState => ({
    id,
    revision,
    status,
    progress: at,
    usage,
    headline,
    endUnsaved,
    error,
    errorReason,
    remoteText,
  });
  const put = (changed: Simulation): Simulation => {
    simulations = simulations.map((one) => (one.id === changed.id ? changed : one));
    return changed;
  };

  const meddled = new Set<string>();
  /** Lets an agent change a simulation, once for each mark, when its question has `mark` in it. */
  const meddle = (id: string, mark: string): void => {
    const before = found(simulations, id, "simulation");
    if (!before.config.question.includes(mark) || meddled.has(mark)) return;
    meddled.add(mark);
    const revision = before.revision + 1;
    const ran = RUNS_ELSEWHERE[mark];
    const startedAt = nextStart();
    const finishedAt = ran === "running" ? null : startedAt;
    if (ran && ran !== "running") keepRun(providers.find((one) => one.id === before.config.providerId), before.config.model);
    if (ran) put({ ...before, status: ran, usage: { ...noUsage, calls: 48, steps: 48 }, startedAt, finishedAt, revision, progress: progress(ran, 1, before.config.rounds) });
    else put({ ...before, config: { ...before.config, question: AGENT_QUESTION }, revision });
  };
  const sameRevision = (expected: number | null | undefined, stored: number): void => {
    if (typeof expected === "number" && expected !== stored) conflict(refusals.changed, "revision_changed");
  };
  /** What a caller sends of a setup, with the engine's own values for the rest. */
  const checked = (draft: ConfigDraft): SimulationConfig => {
    const config = tidy({ ...defaults, ...draft });
    refuse(outOfRange(config, maxTemperature));
    return config;
  };
  const problemsOf = (config: SimulationConfig): FieldError[] =>
    missing(config, config.question === UNRUNNABLE ? undefined : providers.find(({ id }) => id === config.providerId));

  const estimate = (id: string | null | undefined, draft: ConfigDraft): Estimate => {
    if (draft.question === UNPRICED) fail({ code: "internal", message: refusals.internal });
    const config = checked(draft);
    const estimated = estimateOf(config, problemsOf(config));
    const before = simulations.find((one) => one.id === id);
    const from = before && origins.get(before.id);
    if (!before || !from) return estimated;
    const { config: kept, origin } = carryOver(before.config, from, config);
    return { ...estimated, warnings: [...estimated.warnings, ...statementWarnings(origin, kept)] };
  };

  const loadSample = (): { spaceId: string; simulationId: string; created: boolean } => {
    const pricing = space("Pricing changes");
    const first = simulation(pricing.id, "Raise the monthly plan to $49", "completed", 6, {
      factors: [{ id: "f1", name: "Monthly price", value: "$49, up from $39", note: "First rise in three years" }],
      proposition: "The new monthly price is fair.",
      context: "The service has 12,000 customers. Two competitors raised their prices last year.",
      population: {
        size: 24,
        segments: [
          { id: "s1", name: "Freelancers", description: "Pay for it themselves and watch every bill.", share: 60 },
          { id: "s2", name: "Small teams", description: "Expense it and care about support.", share: 40 },
        ],
      },
      outcomes: [
        {
          id: "o1",
          kind: "choice",
          prompt: "What will you do at the next renewal?",
          options: ["Stay", "Downgrade", "Leave"],
          scaleMin: null,
          scaleMax: null,
          minLabel: null,
          maxLabel: null,
        },
      ],
      events: [{ id: "e1", round: 3, content: "A competitor offers half price for the first year." }],
      model: "gpt-5-mini",
      seed: 41,
    });
    const providerId = providers[0]?.id ?? null;
    simulation(pricing.id, "Remove the free tier", "running", 4, { rounds: 8, providerId });
    simulation(pricing.id, "Annual billing by default", "draft", 0, {
      providerId,
      question: "How will customers react if annual billing becomes the default?",
    });
    const transit = space("City transit");
    simulation(transit.id, "Close Harbour Street to cars", "completed", 8, { rounds: 8, providerId });
    simulation(transit.id, "Night buses every 20 minutes", "failed", 2, { providerId });
    simulation(transit.id, "Contactless fares only", "cancelled", 3, { providerId });
    return { spaceId: pricing.id, simulationId: first.id, created: true };
  };

  const models = ["gpt-5-mini", "gpt-5", "gpt-5-nano"];
  const drafts: ProviderDraft[] = [
    { name: "OpenAI", kind: "openai", baseUrl: "https://api.openai.com/v1", apiKey: "key", defaultModel: "gpt-5-mini", models },
    { name: "Ollama", kind: "openai", baseUrl: "http://localhost:11434/v1", defaultModel: "llama3.3", models: ["llama3.3", "qwen3:14b"] },
    { name: "Office server", kind: "openai", baseUrl: REFUSED, apiKeyEnv: "OFFICE_KEY", defaultModel: "" },
  ];
  providers = drafts.slice(0, endpoints).map((draft) => provider(draft));
  // The ones that work were tested when they were added.
  for (const one of providers) if (one.defaultModel) keepTest(one, one.id, true);
  if (library) {
    const { spaceId } = loadSample();
    const providerId = providers[0]?.id ?? null;
    for (const [name, config] of Object.entries(saved)) simulation(spaceId, name, "draft", 0, { providerId, ...config });
  }

  const counted = (one: Space): Space => ({
    ...one,
    simulationCount: simulations.filter(({ spaceId }) => spaceId === one.id).length,
  });

  const answers: Answers = {
    "app/info": () => ({ version: "0.1.0", dataDir, empty: spaces.length === 0 }),
    "app/sample/load": loadSample,
    "spaces/list": () => spaces.map(counted),
    "spaces/create": ({ name }) => {
      const kept = named(name, LIMITS.spaceName);
      return kept === UNSAVABLE ? fail({ code: "storage", message: NOT_WRITTEN, reason: "disk_full" }) : space(kept);
    },
    "spaces/update": ({ id, name, description }) => {
      const kept = typeof name === "string" ? named(name, LIMITS.spaceName) : undefined;
      const before = found(spaces, id, "space");
      const changed = { ...before, name: kept ?? before.name, description: description?.trim() ?? before.description };
      spaces = spaces.map((one) => (one.id === id ? changed : one));
      return counted(changed);
    },
    "spaces/delete": ({ id }) => {
      found(spaces, id, "space");
      spaces = spaces.filter((one) => one.id !== id);
      simulations = simulations.filter((one) => one.spaceId !== id);
      return { id };
    },
    "providers/presets": () => presets,
    "providers/list": () => providers,
    "providers/create": (draft) => {
      if (!draft.kind) refuse([{ field: "kind", message: endpointWords.kind, reason: null }]);
      const made = provider(draft);
      named(made.name, ENDPOINT_NAME);
      providers = [...providers, made];
      return made;
    },
    "providers/update": ({ id, sendKeyTo, ...draft }) => {
      const changed = provider(draft, found(providers, id, "endpoint"), sendKeyTo);
      named(changed.name, ENDPOINT_NAME);
      providers = providers.map((one) => (one.id === id ? changed : one));
      return changed;
    },
    "providers/delete": ({ id }) => {
      found(providers, id, "endpoint");
      providers = providers.filter((one) => one.id !== id);
      return { id };
    },
    "providers/test": (probe) => {
      const tested = probed(probe);
      const model = probe.model?.trim() || tested.defaultModel;
      const failure = failureOf(tested, model === "");
      // Without a model, only an endpoint that keeps its list from strangers says that the key is right.
      const keyChecked = failure || model || tested.keySource === "none" ? null : tested.baseUrl !== OPEN_LIST;
      if (!failure && keyChecked !== false) keepTest(tested, probe.id, true);
      if (failure?.reason === "key_rejected") keepTest(tested, probe.id, false);
      return {
        ok: failure === null,
        model,
        keyChecked,
        latencyMs: 640,
        error: failure?.message ?? null,
        errorReason: failure?.reason ?? null,
        remoteText: failure?.remoteText ?? null,
        warning: tested.warning,
        warnings: tested.warnings,
      };
    },
    "providers/models": (probe) => {
      const from = probed(probe);
      const { warning, warnings } = from;
      return asked(from, { models: from.baseUrl.includes("11434") ? ["llama3.3", "qwen3:14b"] : models, warning, warnings }, true);
    },
    "population/suggest": ({ providerId }) =>
      asked(found(providers, providerId, "endpoint"), {
        segments: [
          { id: nextId(), name: "Long-time members", description: "Joined years ago and know the staff by name.", share: 40 },
          { id: nextId(), name: "New members", description: "Joined in the last year for the vegetable box.", share: 35 },
          { id: nextId(), name: "Volunteers", description: "Work a shift each month and feel they already contribute.", share: 25 },
        ],
      }),
    "simulations/list": ({ spaceId }) =>
      simulations
        .filter((one) => !spaceId || one.spaceId === spaceId)
        .map(summary)
        .reverse(),
    "simulations/get": ({ id }) => shown(found(simulations, id, "simulation")),
    "simulations/progress": ({ id }) => runState(found(simulations, id, "simulation")),
    "simulations/create": ({ spaceId, name, config }) => {
      const kept = named(name, LIMITS.simulationName);
      const setup = checked(config ?? {});
      spaceThere(spaceId);
      return shown(simulation(spaceId, kept, "draft", 0, setup));
    },
    "simulations/update": ({ id, name, spaceId, config, expectedRevision }) => {
      for (const mark of [CONTESTED, ...Object.keys(RUNS_ELSEWHERE)]) meddle(id, mark);
      const kept = typeof name === "string" ? named(name, LIMITS.simulationName) : undefined;
      const setup = config ? checked(config) : undefined;
      if (spaceId) spaceThere(spaceId);
      const before = found(simulations, id, "simulation");
      sameRevision(expectedRevision, before.revision);
      const next = { ...before, name: kept ?? before.name, spaceId: spaceId ?? before.spaceId };
      const moved = next.name !== before.name || next.spaceId !== before.spaceId;
      const revision = before.revision + 1;
      if (!setup) return shown(put(moved ? { ...next, revision } : next));
      if (before.status === "running") conflict(refusals.setupRunning, "already_running");
      if (before.status === "completed") conflict(refusals.setupFinished, "already_completed");
      const carried = carryOver(before.config, origins.get(id) ?? originOf(before.config, false), setup);
      if (JSON.stringify(carried.config) === JSON.stringify(before.config)) return shown(put(moved ? { ...next, revision } : next));
      origins.set(id, carried.origin);
      const clean = before.status === "draft" ? {} : { ...NO_RUN, progress: progress("draft", 0, 0) };
      return shown(put({ ...next, ...clean, config: carried.config, revision }));
    },
    "simulations/duplicate": ({ id, name, spaceId }) => {
      const from = found(simulations, id, "simulation");
      const written = from.config.proposition;
      const config = { ...from.config, proposition: written || from.proposition };
      const names = simulations.map((one) => one.name);
      const called = typeof name === "string" ? named(name, LIMITS.simulationName) : copyName(from.name, names);
      const copy = simulation(spaceId ?? from.spaceId, called, "draft", 0, config);
      origins.set(copy.id, (written ? origins.get(id) : undefined) ?? originOf(config, true));
      originals.set(copy.id, id);
      return shown(copy);
    },
    "simulations/delete": ({ id }) => {
      found(simulations, id, "simulation");
      simulations = simulations.filter((one) => one.id !== id);
      return { id };
    },
    "simulations/estimate": ({ id, config }) => estimate(id, config ?? found(simulations, id ?? "", "simulation").config),
    "simulations/run": ({ id, expectedRevision }) => {
      meddle(id, RACED);
      const before = found(simulations, id, "simulation");
      sameRevision(expectedRevision, before.revision);
      const { config } = before;
      refuse(problemsOf(config));
      if (before.status === "running") conflict(refusals.alreadyRunning, "already_running");
      if (before.status === "completed") conflict(refusals.finished, "already_completed");
      const on = providers.find((one) => one.id === config.providerId);
      if (on) runsOn.set(id, on);
      const run = put({
        ...before,
        ...NO_RUN,
        config: { ...config, seed: config.seed ?? 41 },
        revision: before.revision + 1,
        status: "running",
        progress: progress("running", 0, config.rounds),
        providerName: on?.name ?? null,
        model: config.model || on?.defaultModel || null,
        startedAt: nextStart(),
      });
      return runState(run);
    },
    "simulations/cancel": ({ id }) => {
      const before = found(simulations, id, "simulation");
      if (before.status !== "running") conflict(refusals.notRunning);
      keepRun(runsOn.get(id), before.model);
      return runState(put({ ...before, status: "cancelled", usage: { ...noUsage, calls: 24, steps: 24 }, finishedAt: before.startedAt }));
    },
    "simulations/export": ({ id, format }) => ({
      fileName: `simulation.${format === "json" ? "json" : "md"}`,
      mediaType: "text/plain",
      content: found(simulations, id, "simulation").name,
    }),
  };

  return async (route: string, body: string): Promise<string> => {
    const answer = answers[route as RouteName] as ((body: unknown) => unknown) | undefined;
    if (!answer) return fail({ code: "not_found", message: fill(refusals.route, quotedLast(route)) });
    const reply = JSON.stringify(answer(JSON.parse(body)));
    const delay = delays[route as RouteName];
    if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
    return reply;
  };
}
