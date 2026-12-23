/**
 * What the engine answers about the lists as a whole and about its own runs, made from the lists of a stand-in for it.
 * For the fakes of the tests: `useTransport(withLibrary(fake))`. `.live/lists.test.tsx` holds it against the real core.
 */
import type { Transport } from "../src/api/client";
import type { AppInfo, Library, LibraryRequest, RunsStopped, SimulationSummary, Space } from "../src/api/types";

export interface Runs {
  /** Names of the simulations another program runs, as the MCP server does. */
  elsewhere?: readonly string[];
  /** Names of the simulations whose runs do not end in time when all are stopped. */
  stuck?: readonly string[];
}

export function withLibrary(core: Transport, { elsewhere = [], stuck = [] }: Runs = {}): Transport {
  let version = 0;
  let known = new Map<string, string>();
  let knownSpaces = "";
  const list = async (): Promise<SimulationSummary[]> => JSON.parse(await core("simulations/list", "{}")) as SimulationSummary[];
  const own = async (): Promise<SimulationSummary[]> =>
    (await list()).filter(({ name, status }) => status === "running" && !elsewhere.includes(name));

  const read = async ({ since }: LibraryRequest): Promise<Library> => {
    const [spaces, simulations] = await Promise.all([core("spaces/list", "{}"), list()]);
    const now = new Map(simulations.map((one) => [one.id, JSON.stringify(one)]));
    // This keeps one state only, so an answer to any other `since` has everything.
    const whole = since !== `v${version}` || [...known.keys()].some((id) => !now.has(id));
    const changed = whole ? simulations : simulations.filter(({ id }) => known.get(id) !== now.get(id));
    // The engine sends the spaces along with any change, as they count their simulations.
    const news = whole || changed.length > 0 || spaces !== knownSpaces;
    if (news) version += 1;
    known = now;
    knownSpaces = spaces;
    return { version: `v${version}`, whole, spaces: news ? (JSON.parse(spaces) as Space[]) : null, simulations: changed };
  };
  const stop = async (): Promise<RunsStopped> => {
    const running = await own();
    const [left, over] = [running.filter(({ name }) => stuck.includes(name)), running.filter(({ name }) => !stuck.includes(name))];
    await Promise.all(over.map(({ id }) => core("simulations/cancel", JSON.stringify({ id }))));
    return { stillRunning: left.map(({ id }) => id) };
  };
  return async (route, body) => {
    if (route === "library/read") return JSON.stringify(await read(JSON.parse(body) as LibraryRequest));
    if (route === "app/runs/stop") return JSON.stringify(await stop());
    if (route !== "app/info") return core(route, body);
    const info = JSON.parse(await core(route, body)) as AppInfo;
    return JSON.stringify({ ...info, ownRuns: (await own()).map(({ id }) => id) });
  };
}
