/**
 * Stands in for the core in tests of the interface: the routes the shell uses, kept in memory. Its sample has
 * a simulation in most states. `.live/core.test.tsx` runs on the real core.
 */
import type { Transport } from "../src/api/client";
import type { ApiError, Progress, RouteName, Routes, SimulationStatus, SimulationSummary, Space } from "../src/api/types";

type Answers = { [R in RouteName]?: (body: Routes[R]["request"]) => unknown };

const now = "2026-01-05T09:00:00Z";

/** What the bridge rejects with. */
const fail = (error: Omit<ApiError, "fields">): never => {
  throw new Error(JSON.stringify({ ...error, fields: [] }));
};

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

export function fakeCore(): Transport {
  let spaces: Space[] = [];
  let simulations: SimulationSummary[] = [];
  let created = 0;
  const nextId = (): string => `id-${++created}`;

  const space = (name: string): Space => {
    const made = { id: nextId(), name, description: "", simulationCount: 0, createdAt: now, updatedAt: now };
    spaces = [...spaces, made];
    return made;
  };
  const simulation = (spaceId: string, name: string, status: SimulationStatus, round: number, rounds: number) => {
    const made: SimulationSummary = {
      id: nextId(),
      spaceId,
      name,
      status,
      question: "",
      progress: progress(status, round, rounds),
      rounds,
      populationSize: 24,
      error: null,
      headline: null,
      sample: false,
      createdAt: now,
      updatedAt: now,
      startedAt: null,
      finishedAt: null,
    };
    simulations = [...simulations, made];
    return made;
  };
  const found = <T extends { id: string }>(list: T[], id: string, what: string): T =>
    list.find((one) => one.id === id) ??
    fail({ code: "not_found", message: `This ${what} no longer exists. It may have been deleted.` });

  const answers: Answers = {
    "app/info": () => ({ version: "0.1.0", dataDir: "data/current", empty: spaces.length === 0 }),
    "app/sample/load": () => {
      const pricing = space("Pricing changes");
      const first = simulation(pricing.id, "Raise the monthly plan to $49", "completed", 6, 6);
      simulation(pricing.id, "Remove the free tier", "running", 4, 8);
      simulation(pricing.id, "Annual billing by default", "draft", 0, 6);
      const transit = space("City transit");
      simulation(transit.id, "Close Harbour Street to cars", "completed", 8, 8);
      simulation(transit.id, "Night buses every 20 minutes", "failed", 2, 6);
      return { spaceId: pricing.id, simulationId: first.id, created: true };
    },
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
    "simulations/list": () => simulations,
    "simulations/update": ({ id, name }) => {
      const changed = { ...found(simulations, id, "simulation"), ...(name ? { name } : {}) };
      simulations = simulations.map((one) => (one.id === id ? changed : one));
      return changed;
    },
    "simulations/duplicate": ({ id }) => {
      const from = found(simulations, id, "simulation");
      return simulation(from.spaceId, `${from.name} copy`, "draft", 0, from.rounds);
    },
    "simulations/delete": ({ id }) => {
      found(simulations, id, "simulation");
      simulations = simulations.filter((one) => one.id !== id);
      return { id };
    },
  };

  return async (route: string, body: string): Promise<string> => {
    const answer = answers[route as RouteName] as ((body: unknown) => unknown) | undefined;
    if (!answer) return fail({ code: "not_found", message: `There is no route named ${route}.` });
    return JSON.stringify(answer(JSON.parse(body)));
  };
}
