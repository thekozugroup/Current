/**
 * Asks the real core and the fake one the same, step by step, and shows every step they answer differently, for
 * `rules.test.tsx`. Ids and times differ by nature, so an answer holds neither.
 */
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Current } from "current-native";
import { type ApiError, request, type Transport, useTransport } from "../../src/api/client";
import { LIMITS } from "../../src/api/limits";
import type { ConfigDraft, Estimate, Provider, ProviderProbe, ProviderTestResult, RunState, Simulation } from "../../src/api/types";
import { fakeCore } from "../fake-core";
import { ENDPOINT_NAME } from "../setup-rules";

type Steps = [step: string, answer: string][];

const factor = { id: "f1", name: "Fee", value: "$55", note: null };
const outcome = {
  id: "o1",
  kind: "choice" as const,
  prompt: "Will you stay?",
  options: ["Yes", "No"],
  scaleMin: null,
  scaleMax: null,
  minLabel: null,
  maxLabel: null,
};
const segment = (id: string, share: number, name = id) => ({ id, name, description: "", share });
const many = <T,>(count: number, one: (at: number) => T): T[] => Array.from({ length: count }, (_, at) => one(at));

const { people, rounds, activeShare, temperature, concurrency, share } = LIMITS;
/** Reads as a key and is none. */
const FAKE_KEY = `sk-${"a1B2".repeat(8)}`;
/** Setups to take apart, by what is special about them. */
const setups: Record<string, ConfigDraft> = {
  "nothing in it": {},
  "everything missing": {
    factors: [{ ...factor, name: " ", value: "" }],
    population: { size: 24, segments: [segment("a", 0, ""), segment("b", 0, "Staff"), segment("c", 0, "staff")] },
    outcomes: [
      { ...outcome, prompt: "", options: ["One"] },
      { ...outcome, id: "o2", options: ["", "Two"] },
      { ...outcome, id: "o3", options: ["Same", "same"] },
      { ...outcome, id: "o4", kind: "scale", options: [], scaleMin: 5, scaleMax: 5 },
    ],
    events: [{ id: "e1", round: 9, content: "" }],
  },
  "an event without rounds": { question: "Q", rounds: 0, events: [{ id: "e1", round: 1, content: "News" }] },
  "the least of everything": {
    question: "Q",
    population: { size: people.min, segments: [segment("a", share.min), segment("b", share.max)] },
    rounds: rounds.min,
    activeShare: activeShare.min / 100,
    temperature: temperature.min,
    concurrency: concurrency.min,
  },
  "the most of everything": {
    question: "Q",
    population: { size: people.max, segments: many(LIMITS.segments, (at) => segment(`s${at}`, 7)) },
    factors: many(LIMITS.factors, (at) => ({ ...factor, id: `f${at}` })),
    outcomes: many(LIMITS.outcomes, (at) => ({
      ...outcome,
      id: `o${at}`,
      kind: at % 2 ? ("open" as const) : ("choice" as const),
      options: at % 2 ? [] : many(LIMITS.options, (option) => `Choice ${option}`),
    })),
    rounds: rounds.max,
    events: many(LIMITS.events, (at) => ({ id: `e${at}`, round: at + 1, content: "News" })),
    activeShare: activeShare.max / 100,
    temperature: temperature.max,
    concurrency: concurrency.max,
    seed: LIMITS.seed.max,
    stabilityCheck: false,
  },
  "more than the most": {
    question: "é".repeat(2_001),
    proposition: "s".repeat(241),
    population: { size: people.max + 1, segments: many(LIMITS.segments + 1, (at) => segment(`s${at}`, share.max + 1)) },
    factors: many(LIMITS.factors + 1, (at) => ({ ...factor, id: `f${at}`, name: "n".repeat(121) })),
    outcomes: many(LIMITS.outcomes + 1, (at) => ({ ...outcome, id: `o${at}` })),
    events: many(LIMITS.events + 1, (at) => ({ id: `e${at}`, round: 1, content: "News" })),
    rounds: rounds.max + 1,
    activeShare: 1.01,
    temperature: temperature.max + 0.1,
    concurrency: concurrency.max + 1,
  },
  "less than the least": { population: { size: people.min - 1, segments: [] }, activeShare: 0.09, concurrency: 0 },
  "an option too many": { question: "Q", outcomes: [{ ...outcome, options: many(LIMITS.options + 1, (at) => `Choice ${at}`) }] },
  "small segments": { question: "Q", population: { size: 10, segments: [segment("a", 85), segment("b", 10, ""), segment("c", 5)] } },
  "a key for its model": { question: "Q", model: FAKE_KEY },
  "one small segment": { question: "Q", population: { size: 10, segments: [segment("a", 90), segment("b", 10, "Staff")] } },
  "texts of several alphabets": {
    question: "Häuser für alle?",
    context: `${"Ä".repeat(3_000)}${"x".repeat(10_000)}`,
    factors: [{ ...factor, name: "Größe", value: "zwölf €", note: "Früher zehn" }],
    outcomes: [{ ...outcome, options: ["Ja, natürlich", "Nein"] }],
    activeShare: 0.35,
    rounds: 7,
    events: [{ id: "e1", round: 2, content: "News" }],
  },
};

/** The parts of a simulation that rules decide. A run that ended on its own or was stopped counts as one thing. */
const seen = ({ name, status, config, revision, proposition, startedAt, finishedAt, copiedFrom }: Simulation) => ({
  name,
  status: status === "failed" || status === "cancelled" ? "ended" : status,
  config: { ...config, providerId: config.providerId && "an endpoint", seed: config.seed && "a seed" },
  revision,
  proposition,
  started: startedAt !== null,
  finished: finishedAt !== null,
  copiedFrom: copiedFrom && copiedFrom.name,
});
const seenProvider = ({ id: _id, createdAt: _made, updatedAt: _changed, ...rest }: Provider) => rest;
/** What a test says, but not how long it took. */
const seenTest = ({ latencyMs: _took, ...rest }: ProviderTestResult) => rest;
const seenRun = ({ status, revision }: RunState) => ({ status, revision });
/** Nothing of the sum is left out: every number is the engine's own. */
const seenEstimate = (estimate: Estimate) => estimate;

/** The same with whether it was tested, but not when. */
const seenTested = ({ testedAt, ...rest }: Provider) => ({ ...seenProvider(rest), tested: !!testedAt });

/** By when a run of these few people is over, in milliseconds. */
const RUN_LIMIT = 30_000;

/** Waits for the end of the run of `id`. */
async function ended(id: string): Promise<Simulation> {
  const limit = Date.now() + RUN_LIMIT;
  for (;;) {
    const now = await request("simulations/get", { id });
    if (now.status !== "running") return now;
    if (Date.now() > limit) throw new Error(`waited ${RUN_LIMIT / 1000} s for the run of “${now.name}” to end`);
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
}

/** Everything that is asked, of whichever core `request` reaches now. `finish` sees a run that gets answers to its end. */
async function askAll(finish: (id: string) => Promise<unknown>): Promise<Steps> {
  const steps: Steps = [];
  /** Asks one thing and notes what came of it, as `view` shows it. */
  async function step<T>(what: string, asked: Promise<T>, view: (answer: T) => unknown = () => "done"): Promise<T | undefined> {
    try {
      const answer = await asked;
      steps.push([what, JSON.stringify(view(answer), sorted)]);
      return answer;
    } catch (reason) {
      const { code, message, fields, reason: why, host, heldBack } = reason as ApiError;
      steps.push([what, JSON.stringify({ code, message, fields, reason: why, host, heldBack }, sorted)]);
      return undefined;
    }
  }
  const { simulationId: finished } = await request("app/sample/load");
  await step("a space without a name", request("spaces/create", { name: " " }));
  await step("a space with a long name", request("spaces/create", { name: "n".repeat(LIMITS.spaceName + 1) }));
  await step("the longest name", request("spaces/create", { name: "n".repeat(LIMITS.spaceName) }));
  const space = await request("spaces/create", { name: " Rules " });
  await step("a space that is gone", request("spaces/update", { id: "gone", name: "New" }));

  const url = "http://127.0.0.1:9/v1";
  const draft = { name: "Nobody home", kind: "openai" as const, baseUrl: url };
  await step("an endpoint without a type", request("providers/create", { name: "One", baseUrl: url }));
  await step("an endpoint with nothing", request("providers/create", { ...draft, name: "", baseUrl: "" }));
  await step("an endpoint without a name", request("providers/create", { ...draft, name: "" }));
  await step("an endpoint with a long name", request("providers/create", { ...draft, name: "n".repeat(ENDPOINT_NAME + 1) }));
  await step("the longest name of an endpoint", request("providers/create", { ...draft, name: "n".repeat(ENDPOINT_NAME) }));
  for (const timeoutSecs of [LIMITS.timeout.min - 1, LIMITS.timeout.max + 1]) {
    await step(`a timeout of ${timeoutSecs}`, request("providers/create", { ...draft, timeoutSecs }));
  }
  const made = await request("providers/create", draft);
  const away = await request("providers/create", { ...draft, name: "Away", baseUrl: "http://models.example.com:8000/v1/", apiKey: "k" });
  await step("an endpoint", Promise.resolve(made), seenProvider);
  await step("an endpoint without encryption", Promise.resolve(away), seenProvider);
  const headers = { "X-Team": "one", "x-title": "Current" };
  await step("one with headers", request("providers/update", { id: away.id, headers }), seenProvider);
  // Nothing answers at the closed port, which says nothing for or against the settings.
  const tests = (what: string, probe: ProviderProbe) => step(what, request("providers/test", probe), seenTest);
  await tests("a test without a model", { id: made.id });
  await tests("a test of a model", { id: made.id, model: " none " });
  await tests("a test of what is typed", { draft });
  await tests("a test of a default model that is typed", { id: made.id, draft: { defaultModel: "typed" } });
  await step("models of what does not answer", request("providers/models", { id: made.id }));
  await step("one with a default model", request("providers/update", { id: made.id, defaultModel: "none" }), seenProvider);
  await step("one without it again", request("providers/update", { id: made.id, defaultModel: "" }), seenProvider);
  await step("a header without its value", request("providers/create", { ...draft, headers: { "X-Team": "[hidden]" } }));
  // Every request that would send something is refused before it does. None of these reaches a host.
  const moved = { baseUrl: "https://API.example.com:443/v1" };
  const moves = (what: string, change: object) => step(what, request("providers/update", { id: away.id, ...change }), seenProvider);
  await moves("one whose key would move", moved);
  await moves("one allowed for another host", { ...moved, sendKeyTo: "example.com" });
  await step("a test with the saved key elsewhere", request("providers/test", { id: away.id, draft: moved }));
  await step("models with the saved key elsewhere", request("providers/models", { id: away.id, draft: moved }));
  await step("a test of a model that is a key", request("providers/test", { id: away.id, model: FAKE_KEY }));
  await moves("another port", { baseUrl: "http://models.example.com:8001/v1" });
  await moves("one whose key is entered, but not its header", { ...moved, apiKey: "k" });
  await moves("one whose header is not entered", { ...moved, apiKey: "k", headers: { ...headers, "X-Team": "[hidden]" } });
  await moves("one with both entered", { ...moved, apiKey: "k", headers });
  await moves("one confirmed by the host alone", { baseUrl: "http://models.example.com:8000/v1", sendKeyTo: "models.example.com:8000" });
  await moves("one that is allowed", { baseUrl: "http://models.example.com:8000/v1", sendKeyTo: "http://models.example.com:8000" });
  // It has both of these now, and is encrypted. Losing that is asked about too, by a name that says so.
  await moves("the same server, encrypted", { baseUrl: "https://models.example.com:8000/v1" });
  await moves("one that would lose encryption", { baseUrl: "http://models.example.com:8000/v1" });
  await moves("one that would lose it, confirmed by the host alone", { baseUrl: "http://models.example.com:8000/v1", sendKeyTo: "models.example.com:8000" });
  await moves("one allowed without encryption", { baseUrl: "http://models.example.com:8000/v1", sendKeyTo: "http://models.example.com:8000" });
  await moves("one unencrypted elsewhere", { baseUrl: "http://other.example.com/v1" });
  await moves("one allowed unencrypted elsewhere", { baseUrl: "http://other.example.com/v1", sendKeyTo: " HTTP://other.example.com " });
  await moves("the port of http, encrypted", { baseUrl: "https://other.example.com:80/v1" });
  await moves("the usual port of http", { baseUrl: "http://other.example.com/v1", sendKeyTo: "http://other.example.com" });
  await moves("the usual port of https", { baseUrl: "https://other.example.com/v1" });
  await moves("the usual port of http again", { baseUrl: "http://other.example.com/v1" });
  await moves("this computer", { baseUrl: "http://localhost:8000/v1" });
  await moves("this computer, allowed", { baseUrl: "http://localhost:8000/v1", sendKeyTo: "localhost:8000" });
  await moves("one without its key and header", { ...moved, apiKey: "", headers: {} });
  await step("the same later", request("providers/list"), (all) => all.map(seenProvider));
  await step("an endpoint that is gone", request("providers/delete", { id: "gone" }));

  for (const [what, config] of Object.entries(setups)) {
    await step(`${what}, reckoned`, request("simulations/estimate", { config }), seenEstimate);
    await step(`${what}, on an endpoint`, request("simulations/estimate", { config: { ...config, providerId: made.id } }), seenEstimate);
    await step(`${what}, saved`, request("simulations/create", { spaceId: space.id, name: what, config }), seen);
  }
  await step("a simulation in no space", request("simulations/create", { spaceId: "gone", name: "One" }));
  await step("a simulation with a long name", request("simulations/create", { spaceId: space.id, name: "n".repeat(LIMITS.simulationName + 1) }));
  await step("a simulation that is gone", request("simulations/get", { id: "gone" }));

  const config: ConfigDraft = { question: "Is $55 fair?", proposition: "$55 is fair.", factors: [factor], providerId: made.id, model: "none" };
  const { id } = await request("simulations/create", { spaceId: space.id, name: "One", config });
  const copyOf = (of: string) => request("simulations/duplicate", { id: of });
  const update = (what: string, change: object) => step(what, request("simulations/update", { id, ...change }), seen);
  await update("nothing changed", {});
  await update("the same name", { name: " One " });
  await update("another name", { name: "Two" });
  await update("the same setup", { config });
  await update("an earlier revision", { config, expectedRevision: 1 });
  await update("another setup and name", { name: "Three", config: { ...config, rounds: 3 }, expectedRevision: 2 });
  const other = { ...config, question: "Is $60 fair?", factors: [{ ...factor, value: "$60" }] };
  await step("a statement that fits no more", request("simulations/estimate", { id, config: other }), ({ warnings }) => warnings);
  await step("a run that is stopped before it starts", request("simulations/cancel", { id }));
  await step("a run of an earlier revision", request("simulations/run", { id, expectedRevision: 1 }));
  await step("a run", request("simulations/run", { id, expectedRevision: 3 }), seenRun);
  await update("the setup of a running one", { config: { ...config, rounds: 2 } });
  await update("the same setup of a running one", { config });
  await update("the name of a running one", { name: "Four" });
  await step("a second start", request("simulations/run", { id }));
  await step("its end", request("simulations/cancel", { id }));
  const over = await ended(id);
  await step("the one that ended", Promise.resolve(over), seen);
  // Nothing answered this run, so it is no test of the endpoint.
  const endpointNow = (what: string, change: object) => step(what, request("providers/update", { id: made.id, ...change }), seenProvider);
  await endpointNow("its endpoint after a run without answers", {});
  await endpointNow("its endpoint with another model", { defaultModel: "other" });
  await endpointNow("its endpoint at another address", { baseUrl: "http://127.0.0.1:9/v2" });
  await endpointNow("its endpoint as it was", { defaultModel: "", baseUrl: url });
  await step("a copy of it", request("simulations/duplicate", { id }), seen);
  await update("its own setup again", { config: over.config });
  await update("another setup for it", { config: { ...config, rounds: 2 } });
  await step("a copy of a copy", copyOf(id).then((copy) => copyOf(copy.id)), seen);
  await step("a copy with a name", request("simulations/duplicate", { id, name: " Mine " }), seen);
  const long = await request("simulations/create", { spaceId: space.id, name: `é${"n".repeat(LIMITS.simulationName - 1)}` });
  await step("a copy of the longest name", copyOf(long.id), seen);

  const kept = await request("simulations/create", { spaceId: space.id, name: "Kept" });
  const keptCopy = await copyOf(kept.id);
  await request("simulations/update", { id: kept.id, name: "Renamed" });
  await step("a copy whose original has another name", request("simulations/get", { id: keptCopy.id }), seen);
  await request("simulations/delete", { id: kept.id });
  await step("a copy whose original is gone", request("simulations/get", { id: keptCopy.id }), seen);

  // `endpoint.mjs` answers these runs. What it answers counts for the address, the key and the headers it was asked with.
  const answering = await request("providers/create", { name: "Pretend", kind: "openai", baseUrl: "http://127.0.0.1:47913/v1", defaultModel: "pretend", apiKey: "k" });
  const runOn = async (model: string): Promise<void> => {
    const small = { question: "Is it fair?", proposition: "It is fair.", providerId: answering.id, model, rounds: 0, population: { size: 4, segments: [] } };
    const { id: run } = await request("simulations/create", { spaceId: space.id, name: "Answered", config: small });
    await request("simulations/run", { id: run });
    await finish(run);
  };
  const answeringNow = (what: string, change: object = {}) => step(what, request("providers/update", { id: answering.id, ...change }), seenTested);
  await answeringNow("an endpoint before its first run");
  await runOn("");
  await answeringNow("it after a run that got answers");
  await answeringNow("it with another model", { defaultModel: "other" });
  await answeringNow("it at another address", { baseUrl: "http://127.0.0.1:47913/v2" });
  await answeringNow("it back at the address of the run", { baseUrl: "http://127.0.0.1:47913/v1" });
  await answeringNow("it with another key", { apiKey: "other" });
  await answeringNow("it with the key of the run", { apiKey: "k" });
  await runOn("refused");
  await answeringNow("it after a run whose key was rejected");
  await runOn("");
  await answeringNow("it after another run that got answers");

  await step("deleting the endpoint", request("providers/delete", { id: made.id }));
  await step("a run without its endpoint", request("simulations/run", { id }));

  const whole = await request("simulations/get", { id: finished });
  await step("another setup for a finished one", request("simulations/update", { id: finished, config: { ...whole.config, rounds: 1 } }));
  await step("the same setup for a finished one", request("simulations/update", { id: finished, config: whole.config }));
  await step("a finished one again", request("simulations/run", { id: finished }));
  return steps;
}

/** Writes the keys of an object in one order, as the two cores have theirs. */
function sorted(_key: string, value: unknown): unknown {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return value;
  return Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)));
}

/** Two answers from a little before the place where they part. */
function apart(core: string, fake = ""): string {
  let at = 0;
  while (at < core.length && core[at] === fake[at]) at++;
  const from = Math.max(0, at - 60);
  return `core …${core.slice(from, at + 120)} | fake …${fake.slice(from, at + 120)}`;
}

const lines = signal<string[]>([]);
async function compare(): Promise<void> {
  const real: Transport = (route, body) => Current.request(route, body);
  useTransport(real);
  const engine = await askAll(ended);
  useTransport(fakeCore());
  const fake = new Map(await askAll((id) => request("simulations/cancel", { id })));
  const different = engine.filter(([step, answer]) => fake.get(step) !== answer);
  lines.set([
    ...different.map(([step, answer]) => `${step}: ${apart(answer, fake.get(step))}`),
    `${engine.length} steps compared, ${different.length} differ.`,
  ]);
}
void compare().catch((error: Error) => lines.set([`stopped: ${error.message}`]));

mount(() => (
  <Window id="main">
    {() => (
      <View class="p-4">
        <Each of={lines()}>{(line) => <Text>{line()}</Text>}</Each>
      </View>
    )}
  </Window>
));
