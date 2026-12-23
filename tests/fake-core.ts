/**
 * Stands in for the core in tests of the interface: the routes the sidebar, the setup and the settings use,
 * kept in memory. Its sample has a simulation in every state. A page that asks for more is told there is no
 * such route. `.live/core.test.tsx` runs on the real core.
 */
import type { Transport } from "../src/api/client";
import type {
  ApiError,
  ConfigDraft,
  Estimate,
  FieldError,
  Progress,
  Provider,
  ProviderDraft,
  ProviderPreset,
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

type Answers = { [R in RouteName]?: (body: Routes[R]["request"]) => unknown };

const now = "2026-01-05T09:00:00Z";

/** What the bridge rejects with. */
const fail = (error: Omit<ApiError, "fields" | "remoteText"> & { fields?: FieldError[]; remoteText?: string }): never => {
  throw new Error(JSON.stringify({ fields: [], remoteText: null, ...error }));
};
const invalid = (field: string, message: string): never =>
  fail({ code: "invalid", message, fields: [{ field, message }] });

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
/** An endpoint at this address is reached without encryption. */
export const PLAIN = "http://models.example.com:8000/v1";
/** A run with this question cannot start: its endpoint cannot be used. */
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
/** What the agent makes of such a question. */
export const AGENT_QUESTION = "What does the agent want to know?";

/** What the fake takes for a pasted key, and for something that may be one. */
const isKey = (text: string | null | undefined): boolean => /^sk-/.test(text ?? "");
const MAYBE_KEY = /[0-9a-f]{32}/;

/** What an endpoint at `REFUSED` says itself. */
export const REMOTE = "Incorrect API key provided. You can find your key in the dashboard.";

/** What the core starts with. */
export interface Scenario {
  /** How many endpoints there are, up to 3. */
  endpoints?: number;
  /** Whether the sample's spaces are there from the start. */
  library?: boolean;
}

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

const questions: Record<string, string> = {
  "Raise the monthly plan to $49": "Will customers stay if the monthly plan goes from $39 to $49?",
  "Night buses every 20 minutes": "Would you leave the car at home if night buses ran every 20 minutes?",
};

/** What keeps a setup from running, by the core's rules for what a run needs. */
function problemsOf(config: SimulationConfig, endpoint: Provider | undefined): FieldError[] {
  const problems: FieldError[] = [];
  const need = (ok: boolean, field: string, message: string): void => {
    if (!ok) problems.push({ field: `config.${field}`, message });
  };
  need(!!config.question.trim(), "question", "Write the question you want answered.");
  need(config.providerId !== null, "providerId", "Choose an endpoint to run on.");
  config.factors.forEach((factor, i) => {
    need(!!factor.name.trim(), `factors[${i}].name`, "Name this factor or remove it.");
    need(!!factor.value.trim(), `factors[${i}].value`, "Enter a value for this factor or remove it.");
  });
  const { segments } = config.population;
  const names = segments.map(({ name }) => name.trim().toLowerCase());
  names.forEach((name, i) => {
    need(!!name, `population.segments[${i}].name`, "Name this segment or remove it.");
    need(!name || names.indexOf(name) === i, `population.segments[${i}].name`, "Give each segment a different name.");
  });
  const total = segments.reduce((sum, { share }) => sum + share, 0);
  need(segments.length === 0 || total > 0, "population.segments", "Give at least one segment a share above 0.");
  config.outcomes.forEach((outcome, i) => {
    need(!!outcome.prompt.trim(), `outcomes[${i}].prompt`, "Write the question for this outcome or remove it.");
    if (outcome.kind === "choice") need(outcome.options.length >= 2, `outcomes[${i}].options`, "Add between 2 and 10 options.");
    if (outcome.kind === "scale") {
      need((outcome.scaleMin ?? 0) < (outcome.scaleMax ?? 10), `outcomes[${i}].scaleMax`, "Set the highest value above the lowest.");
    }
  });
  config.events.forEach((event, i) => {
    need(!!event.content.trim(), `events[${i}].content`, "Write what happens or remove this event.");
    need(event.round >= 1 && event.round <= config.rounds, `events[${i}].round`, `Choose a round between 1 and ${config.rounds}.`);
  });
  if (config.providerId !== null) {
    const usable = endpoint !== undefined && config.question !== UNRUNNABLE;
    need(usable, "providerId", "The endpoint for this simulation was deleted. Choose another one.");
    need(!usable || !!(config.model || endpoint?.defaultModel), "model", "Choose a model, or set a default model for the endpoint.");
  }
  return problems;
}

/** The core's one warning about all segments that are too small. */
function smallSegments(segments: Estimate["segments"]): string[] {
  const small = segments.filter(({ size }) => size < 3);
  const [only] = small;
  if (!only) return [];
  if (small.length > 1) {
    return [`${small.length} segments get fewer than 3 people each, which says very little. Add people or use fewer segments.`];
  }
  const name = only.name ? `“${only.name}”` : `Segment ${segments.indexOf(only) + 1}`;
  const people = only.size === 1 ? "person" : "people";
  return [`${name} gets ${only.size} ${people}. Results for fewer than 3 people say very little. Raise its share or the number of people.`];
}

export function fakeCore({ endpoints = 0, library = false }: Scenario = {}): Transport {
  let spaces: Space[] = [];
  let simulations: Simulation[] = [];
  let providers: Provider[] = [];
  let created = 0;
  const nextId = (): string => `id-${++created}`;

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
    const whole = { ...defaults, question: questions[name] ?? `${name}?`, ...config };
    const made: Simulation = {
      id: nextId(),
      spaceId,
      name,
      status,
      config: whole,
      progress: progress(status, round, whole.rounds),
      error: status === "failed" ? "The endpoint rejected the API key (401). Check the key in Settings." : null,
      usage: noUsage,
      headline: null,
      proposition: status === "draft" ? "" : whole.proposition,
      brief: "",
      providerName: status === "draft" ? null : "OpenAI",
      model: null,
      sample: false,
      externalKey: null,
      revision: 1,
      remoteText: status === "failed" ? REMOTE : null,
      createdAt: now,
      updatedAt: now,
      startedAt: null,
      finishedAt: null,
    };
    simulations = [...simulations, made];
    return made;
  };
  const summary = ({ config, ...rest }: Simulation): SimulationSummary => ({
    id: rest.id,
    spaceId: rest.spaceId,
    name: rest.name,
    status: rest.status,
    question: config.question,
    progress: rest.progress,
    rounds: config.rounds,
    populationSize: config.population.size,
    error: rest.error,
    headline: rest.headline,
    sample: rest.sample,
    revision: rest.revision,
    remoteText: rest.remoteText,
    createdAt: rest.createdAt,
    updatedAt: rest.updatedAt,
    startedAt: rest.startedAt,
    finishedAt: rest.finishedAt,
  });
  const provider = (draft: ProviderDraft, before?: Provider): Provider => {
    if (!(draft.name ?? before?.name)?.trim()) invalid("name", "Enter a name.");
    if (!(draft.baseUrl ?? before?.baseUrl)?.startsWith("http")) invalid("baseUrl", "Enter a full URL, for example https://api.example.com/v1.");
    const baseUrl = draft.baseUrl ?? before?.baseUrl ?? "";
    const model = draft.defaultModel ?? before?.defaultModel ?? "";
    if (isKey(draft.name)) invalid("name", "This looks like a key, not a name. Enter it in the API key field instead, where it is kept out of the database.");
    if (isKey(draft.apiKeyEnv)) {
      invalid("apiKeyEnv", "This looks like a key, not the name of a variable. Enter it in the API key field instead, where it is kept out of the database.");
    }
    if (Object.keys(draft.headers ?? {}).some(isKey)) {
      invalid("headers", "The name of a header looks like a key. Enter the key in the API key field instead, or as the header’s value, where it is kept out of the database.");
    }
    const listed = (draft.models ?? []).findIndex(isKey);
    if (listed >= 0) {
      invalid(`models[${listed}]`, "This looks like a key, not a model name. Enter it in the API key field instead, where it is kept out of the database.");
    }
    const stored = draft.apiKey === undefined || draft.apiKey === null ? before?.keySource === "stored" : draft.apiKey !== "";
    const warnings = [
      ...(MAYBE_KEY.test(model)
        ? ["Something in a model name looks like a key. It is stored and shown as it is. If it is a key, enter it in the API key field instead."]
        : []),
      ...(stored && baseUrl === PLAIN ? ["The key is sent unencrypted to models.example.com."] : []),
    ];
    return {
      id: before?.id ?? nextId(),
      name: draft.name ?? before?.name ?? "",
      kind: draft.kind ?? before?.kind ?? "openai",
      baseUrl,
      defaultModel: model,
      models: draft.models ?? before?.models ?? [],
      headers: Object.fromEntries(Object.keys(draft.headers ?? before?.headers ?? {}).map((name) => [name, "[hidden]"])),
      apiKeyEnv: (draft.apiKeyEnv ?? before?.apiKeyEnv) || null,
      keySource: stored ? "stored" : "none",
      warning: warnings.join(" ") || null,
      timeoutSecs: draft.timeoutSecs ?? before?.timeoutSecs ?? 120,
      createdAt: now,
      updatedAt: now,
    };
  };
  const found = <T extends { id: string }>(list: T[], id: string, what: string): T =>
    list.find((one) => one.id === id) ??
    fail({ code: "not_found", message: `This ${what} no longer exists. It may have been deleted.` });
  const probed = ({ id, draft }: { id?: string | null; draft?: ProviderDraft | null }): Provider => {
    const saved = id ? found(providers, id, "provider") : undefined;
    return draft ? provider(draft, saved) : saved!;
  };
  const runState = ({ id, status, progress: at, usage, headline, error, remoteText, revision }: Simulation): RunState => ({
    id,
    revision,
    status,
    progress: at,
    usage,
    headline,
    error,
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
    const ran = mark === RUN_ELSEWHERE ? "cancelled" : mark === FINISHED_ELSEWHERE ? "completed" : null;
    if (ran !== null) put({ ...before, status: ran, startedAt: before.createdAt, revision });
    else put({ ...before, config: { ...before.config, question: AGENT_QUESTION }, revision });
  };
  const sameRevision = (id: string, expected: number | null | undefined): void => {
    if (typeof expected !== "number" || expected === found(simulations, id, "simulation").revision) return;
    fail({
      code: "conflict",
      message: "This simulation changed since it was read, so nothing was done. Load it again and repeat your change.",
    });
  };

  const estimate = (id: string | null | undefined, draft: ConfigDraft): Estimate => {
    const config = { ...defaults, ...draft };
    const { population, rounds, activeShare, stabilityCheck } = config;
    const { size, segments } = population;
    if (draft.question === UNPRICED) fail({ code: "internal", message: "The core is busy." });
    if (draft.temperature !== undefined && draft.temperature > 1) {
      invalid("config.temperature", "This endpoint takes a temperature of 1 at most.");
    }
    if (size < 4 || size > 200) invalid("config.population.size", "Choose between 4 and 200 people.");
    if (rounds < 0 || rounds > 20) invalid("config.rounds", "Choose between 0 and 20 rounds.");
    const activePerRound = Math.ceil(size * activeShare);
    const calls = size * (stabilityCheck ? 4 : 3) + rounds * activePerRound + 6;
    const total = segments.reduce((sum, { share }) => sum + share, 0) || 1;
    const sizes = segments.map(({ id, name, share }) => ({ segmentId: id, name, size: Math.round((share / total) * size) }));
    const before = simulations.find((one) => one.id === id)?.config;
    // The person's own statement may name a value that is another one now.
    const outdated = (before?.factors ?? []).filter(
      ({ id: factor, value }) =>
        config.proposition.includes(value) && config.factors.some((one) => one.id === factor && one.value !== value),
    );
    const problems = problemsOf(config, providers.find((one) => one.id === config.providerId));
    return {
      calls,
      breakdown: {
        prepare: 1,
        population: 3,
        baseline: size,
        stability: stabilityCheck ? size : 0,
        rounds: rounds * activePerRound,
        finalPoll: size,
        themes: 1,
        report: 1,
      },
      promptTokens: calls * 720,
      completionTokens: calls * 110,
      activePerRound,
      segments: sizes,
      warnings: [
        ...smallSegments(sizes),
        ...outdated.map(
          ({ name, value }) =>
            `Your statement mentions “${value}” while “${name}” has another value now. Change the statement, or clear it to have a new one written.`,
        ),
      ],
      secondQuestionCalls: size * 2,
      maxCalls: calls + size * 2,
      problems,
      ready: problems.length === 0,
    };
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
    { name: "OpenAI", baseUrl: "https://api.openai.com/v1", apiKey: "key", defaultModel: "gpt-5-mini", models },
    { name: "Ollama", baseUrl: "http://localhost:11434/v1", defaultModel: "llama3.3", models: ["llama3.3", "qwen3:14b"] },
    { name: "Office server", baseUrl: REFUSED, apiKeyEnv: "OFFICE_KEY", defaultModel: "" },
  ];
  providers = drafts.slice(0, endpoints).map((draft) => provider(draft));
  if (library) loadSample();

  const answers: Answers = {
    "app/info": () => ({ version: "0.1.0", dataDir: "data/current", empty: spaces.length === 0 }),
    "app/sample/load": loadSample,
    "spaces/list": () => spaces,
    "spaces/create": ({ name }) =>
      name === UNSAVABLE ? fail({ code: "storage", message: "The disk is full." }) : space(name),
    "spaces/update": ({ id, name }) => {
      const changed = { ...found(spaces, id, "space"), ...(name ? { name } : {}) };
      spaces = spaces.map((one) => (one.id === id ? changed : one));
      return changed;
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
      const made = provider(draft);
      providers = [...providers, made];
      return made;
    },
    "providers/update": ({ id, ...draft }) => {
      const changed = provider(draft, found(providers, id, "provider"));
      providers = providers.map((one) => (one.id === id ? changed : one));
      return changed;
    },
    "providers/delete": ({ id }) => {
      found(providers, id, "provider");
      providers = providers.filter((one) => one.id !== id);
      return { id };
    },
    "providers/test": (probe) => {
      const { baseUrl, defaultModel, warning } = probed(probe);
      const refused = baseUrl === REFUSED;
      return {
        ok: !refused,
        model: defaultModel || models[0],
        latencyMs: 640,
        error: refused ? "The endpoint rejected the API key (401). Check the key in Settings." : null,
        remoteText: refused ? REMOTE : null,
        warning,
      };
    },
    "providers/models": (probe) => {
      const { baseUrl } = probed(probe);
      if (baseUrl === REFUSED) {
        fail({
          code: "provider",
          message: "The endpoint rejected the API key (401). Check the key in Settings.",
          remoteText: REMOTE,
        });
      }
      return { models: baseUrl.includes("11434") ? ["llama3.3", "qwen3:14b"] : models };
    },
    "population/suggest": ({ providerId }) => {
      if (providers.find((one) => one.id === providerId)?.baseUrl === REFUSED) {
        fail({
          code: "provider",
          message: "The endpoint rejected the API key (401). Check the key in Settings.",
          remoteText: REMOTE,
        });
      }
      return {
        segments: [
          { id: nextId(), name: "Long-time members", description: "Joined years ago and know the staff by name.", share: 40 },
          { id: nextId(), name: "New members", description: "Joined in the last year for the vegetable box.", share: 35 },
          { id: nextId(), name: "Volunteers", description: "Work a shift each month and feel they already contribute.", share: 25 },
        ],
      };
    },
    "simulations/list": () => simulations.map(summary),
    "simulations/get": ({ id }) => found(simulations, id, "simulation"),
    "simulations/create": ({ spaceId, name, config }) => simulation(spaceId, name, "draft", 0, config ?? {}),
    "simulations/update": ({ id, name, spaceId, config, expectedRevision }) => {
      meddle(id, CONTESTED);
      meddle(id, RUN_ELSEWHERE);
      meddle(id, FINISHED_ELSEWHERE);
      sameRevision(id, expectedRevision);
      const before = found(simulations, id, "simulation");
      if (config && before.status === "completed") {
        fail({ code: "conflict", message: "This simulation is finished, so its setup is fixed. Duplicate it to change something." });
      }
      const fresh = config
        ? { config: { ...before.config, ...config }, status: "draft" as const, error: null, remoteText: null, progress: progress("draft", 0, config.rounds ?? 6) }
        : {};
      const revision = before.revision + (config || (name && name !== before.name) ? 1 : 0);
      return put({ ...before, ...(name ? { name } : {}), ...(spaceId ? { spaceId } : {}), ...fresh, revision });
    },
    "simulations/duplicate": ({ id }) => {
      const from = found(simulations, id, "simulation");
      return simulation(from.spaceId, `${from.name} copy`, "draft", 0, from.config);
    },
    "simulations/delete": ({ id }) => {
      found(simulations, id, "simulation");
      simulations = simulations.filter((one) => one.id !== id);
      return { id };
    },
    "simulations/estimate": ({ id, config }) => estimate(id, config ?? found(simulations, id ?? "", "simulation").config),
    "simulations/run": ({ id, expectedRevision }) => {
      meddle(id, RACED);
      sameRevision(id, expectedRevision);
      const before = found(simulations, id, "simulation");
      const problems = problemsOf(before.config, providers.find((one) => one.id === before.config.providerId));
      if (problems.length > 0) fail({ code: "invalid", message: problems[0]!.message, fields: problems });
      return runState(put({ ...before, revision: before.revision + 1, status: "running", error: null, remoteText: null, progress: progress("running", 0, before.config.rounds) }));
    },
    "simulations/cancel": ({ id }) => runState(put({ ...found(simulations, id, "simulation"), status: "cancelled" })),
    "simulations/export": ({ id, format }) => ({
      fileName: `simulation.${format === "json" ? "json" : "md"}`,
      mediaType: "text/plain",
      content: found(simulations, id, "simulation").name,
    }),
  };

  return async (route: string, body: string): Promise<string> => {
    const answer = answers[route as RouteName] as ((body: unknown) => unknown) | undefined;
    if (!answer) return fail({ code: "not_found", message: `There is no route named ${route}.` });
    return JSON.stringify(answer(JSON.parse(body)));
  };
}
