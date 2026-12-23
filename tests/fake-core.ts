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
/** A run with this question cannot start: the core finds a problem that the form does not look for. */
export const UNRUNNABLE = "Unrunnable";

/** What a run of this question takes cannot be worked out, though nothing in the form is wrong. */
export const UNPRICED = "Unpriced";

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
    const whole = { ...defaults, question: questions[name] ?? "", ...config };
    const made: Simulation = {
      id: nextId(),
      spaceId,
      name,
      status,
      config: whole,
      progress: progress(status, round, whole.rounds),
      error: status === "failed" ? "The endpoint refused the key. Check the key in Settings." : null,
      usage: noUsage,
      headline: null,
      proposition: status === "draft" ? "" : whole.proposition,
      brief: "",
      providerName: status === "draft" ? null : "OpenAI",
      model: null,
      sample: false,
      externalKey: null,
      revision: 1,
      remoteText: null,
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
    if (!(draft.name ?? before?.name)?.trim()) invalid("name", "Give the provider a name.");
    if (!(draft.baseUrl ?? before?.baseUrl)?.startsWith("http")) invalid("baseUrl", "Enter an address that starts with http:// or https://.");
    const baseUrl = draft.baseUrl ?? before?.baseUrl ?? "";
    const stored = draft.apiKey === undefined || draft.apiKey === null ? before?.keySource === "stored" : draft.apiKey !== "";
    return {
      id: before?.id ?? nextId(),
      name: draft.name ?? before?.name ?? "",
      kind: draft.kind ?? before?.kind ?? "openai",
      baseUrl,
      defaultModel: draft.defaultModel ?? before?.defaultModel ?? "",
      models: draft.models ?? before?.models ?? [],
      headers: Object.fromEntries(Object.keys(draft.headers ?? before?.headers ?? {}).map((name) => [name, "[hidden]"])),
      apiKeyEnv: (draft.apiKeyEnv ?? before?.apiKeyEnv) || null,
      keySource: stored ? "stored" : "none",
      warning: stored && baseUrl === PLAIN ? "The key is sent unencrypted to models.example.com." : null,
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
  const runState = ({ id, status, progress: at, usage, headline, error }: Simulation): RunState => ({
    id,
    status,
    progress: at,
    usage,
    headline,
    error,
    remoteText: null,
  });
  const put = (changed: Simulation): Simulation => {
    simulations = simulations.map((one) => (one.id === changed.id ? changed : one));
    return changed;
  };

  const estimate = (draft: ConfigDraft): Estimate => {
    const { population, rounds, activeShare, stabilityCheck } = { ...defaults, ...draft };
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
      warnings: sizes
        .filter((one) => one.size < 3)
        .map(
          (one) =>
            `"${one.name}" gets ${one.size} ${one.size === 1 ? "person" : "people"}. Results for fewer than 3 people say very little. Raise its share or the population size.`,
        ),
      secondQuestionCalls: size * 2,
      maxCalls: calls + size * 2,
      problems: [],
      ready: true,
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
    simulation(pricing.id, "Remove the free tier", "running", 4, { rounds: 8 });
    simulation(pricing.id, "Annual billing by default", "draft", 0, {
      question: "How will customers react if annual billing becomes the default?",
    });
    const transit = space("City transit");
    simulation(transit.id, "Close Harbour Street to cars", "completed", 8, { rounds: 8 });
    simulation(transit.id, "Night buses every 20 minutes", "failed", 2, { providerId: providers[0]?.id ?? null });
    simulation(transit.id, "Contactless fares only", "cancelled", 3, {});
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
        error: refused ? "The endpoint refused the request: the API key is missing or wrong (401)." : null,
        warning,
      };
    },
    "providers/models": (probe) => {
      const { baseUrl } = probed(probe);
      if (baseUrl === REFUSED) {
        fail({ code: "provider", message: "The endpoint refused the request: the API key is missing or wrong (401)." });
      }
      return { models: baseUrl.includes("11434") ? ["llama3.3", "qwen3:14b"] : models };
    },
    "population/suggest": () => ({
      segments: [
        { id: nextId(), name: "Long-time members", description: "Joined years ago and know the staff by name.", share: 40 },
        { id: nextId(), name: "New members", description: "Joined in the last year for the vegetable box.", share: 35 },
        { id: nextId(), name: "Volunteers", description: "Work a shift each month and feel they already contribute.", share: 25 },
      ],
    }),
    "simulations/list": () => simulations.map(summary),
    "simulations/get": ({ id }) => found(simulations, id, "simulation"),
    "simulations/create": ({ spaceId, name, config }) => simulation(spaceId, name, "draft", 0, config ?? {}),
    "simulations/update": ({ id, name, spaceId, config }) => {
      const before = found(simulations, id, "simulation");
      const fresh = config
        ? { config: { ...before.config, ...config }, status: "draft" as const, error: null, progress: progress("draft", 0, config.rounds ?? 6) }
        : {};
      return put({ ...before, ...(name ? { name } : {}), ...(spaceId ? { spaceId } : {}), ...fresh });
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
    "simulations/estimate": ({ config }) => estimate(config ?? {}),
    "simulations/run": ({ id }) => {
      const before = found(simulations, id, "simulation");
      if (before.config.question === UNRUNNABLE) {
        invalid("config.providerId", "The provider for this simulation was deleted. Choose another one.");
      }
      return runState(put({ ...before, status: "running", error: null, progress: progress("running", 0, before.config.rounds) }));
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
