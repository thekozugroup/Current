/**
 * Makes the same changes on the real core and on a fake one with `withLibrary`, and shows every step after which they say
 * something else about the lists or the app's own runs, for `lists.test.tsx`. On both, a row of the list has to say of
 * the use of its result what the result itself says, and a run whose people are split evenly has to be a tie.
 */
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Current } from "current-native";
import { request, useTransport } from "../../src/api/client";
import type { SimulationStatus, SimulationSummary } from "../../src/api/types";
import { spokenRow } from "../../src/pages/space/SimulationTable";
import { fakeCore } from "../fake-core";
import { withLibrary } from "../fake-library";
import { fakeResults } from "../results/fake-results";

/** What each row with a result says of its use, beside what the warnings of that result say. */
async function verdicts(): Promise<{ name: string; row: string; results: string }[]> {
  const rows = (await request("simulations/list", {})).filter(({ headline }) => headline !== null);
  const of = async ({ id, name, headline }: SimulationSummary) => {
    const results = await request("simulations/results", { id });
    return { name, row: String(headline?.unusable), results: String(results?.reliability.warnings.some(({ unusable }) => unusable)) };
  };
  return Promise.all(rows.map(of));
}

/** What a row says of the answer most people chose. */
function choice(row: SimulationSummary): string {
  const { topDecision = null, topDecisionResponses = null } = row.headline ?? {};
  const said = /Top choice: [^.]+\./.exec(spokenRow(row))?.[0];
  return JSON.stringify({ status: row.status, error: row.error, topDecision, topDecisionResponses, said });
}

/** Longer than such a run takes on a busy machine, and shorter than the test waits for the first line. */
const RUN_LIMIT = 30_000;

/** Runs a simulation of four people on `endpoint.mjs`, who split evenly over two options. Its space stays, for the test to open. */
async function runTie(): Promise<string> {
  const { id: spaceId } = await request("spaces/create", { name: "Even" });
  const { id: providerId } = await request("providers/create", { name: "Pretend", kind: "openai", baseUrl: "http://127.0.0.1:47913/v1" });
  const config = {
    question: "Will you stay?",
    proposition: "It is worth staying.",
    providerId,
    model: "none",
    rounds: 0,
    population: { size: 4, segments: [] },
    outcomes: [{ id: "stay", prompt: "What will you do?", kind: "choice" as const, options: ["Go", "Stay"], scaleMin: null, scaleMax: null, minLabel: null, maxLabel: null }],
  };
  const { id } = await request("simulations/create", { spaceId, name: "Split", config });
  await request("simulations/run", { id });
  const end = Date.now() + RUN_LIMIT;
  for (;;) {
    const row = (await request("simulations/list", { spaceId })).find((one) => one.id === id)!;
    if (row.status !== "running") return choice(row);
    if (Date.now() > end) throw new Error(`the run on endpoint.mjs did not end in ${RUN_LIMIT / 1000} s, its phase is ${row.progress.phase}`);
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

/** How a run on a closed port ends, stopped or on its own, is a matter of moments. */
const stage = (status: SimulationStatus): string => (status === "failed" || status === "cancelled" ? "ended" : status);

/** Every step with what the core `request` reaches now says after it. */
async function changeAll(): Promise<Map<string, string>> {
  const steps = new Map<string, string>();
  let since: string | undefined;
  const read = async (what: string, from = since): Promise<void> => {
    const { version, whole, spaces, simulations } = await request("library/read", { since: from });
    since = version;
    const changed = simulations.map(({ name, status, endUnsaved, headline }) => `${name}: ${stage(status)}, end unsaved ${endUnsaved}, unusable ${headline?.unusable}`);
    const counts = spaces?.map(({ name, simulationCount }) => `${name}: ${simulationCount}`) ?? null;
    steps.set(what, JSON.stringify({ whole, spaces: counts, simulations: changed.sort() }));
  };
  const own = async (what: string): Promise<void> => {
    steps.set(what, String((await request("app/info")).ownRuns?.length));
  };
  const stop = async (what: string): Promise<void> => {
    steps.set(what, JSON.stringify(await request("app/runs/stop")));
  };

  const space = await request("spaces/create", { name: "Lists" });
  const { id: providerId } = await request("providers/create", { name: "Nobody home", kind: "openai", baseUrl: "http://127.0.0.1:9/v1" });
  const config = { question: "Is it fair?", proposition: "It is fair.", providerId, model: "none" };
  const { id } = await request("simulations/create", { spaceId: space.id, name: "One", config });
  const other = await request("simulations/create", { spaceId: space.id, name: "Two", config });

  await read("the first time");
  await read("nothing changed");
  await request("simulations/update", { id, name: "Renamed" });
  await read("a simulation has another name");
  await request("spaces/update", { id: space.id, name: "Other lists" });
  await read("a space has another name");
  await request("simulations/create", { spaceId: space.id, name: "Three" });
  await read("a new simulation");
  await own("own runs before one");
  await stop("stopping with no run");
  await read("nothing was stopped");
  await request("simulations/run", { id });
  await own("own runs during one");
  await read("a run started");
  await stop("stopping an own run");
  await own("own runs after it");
  await read("the run ended");
  await read("nothing changed since");
  await request("simulations/delete", { id: other.id });
  await read("a simulation is gone");
  await read("nothing changed after that");
  await read("a version nobody gave out", "soon");
  await request("spaces/delete", { id: space.id });
  await read("the space is gone");
  return steps;
}

const lines = signal<string[]>([]);
async function compare(): Promise<void> {
  useTransport((route, body) => Current.request(route, body));
  const real = await changeAll();
  await request("app/sample/load");
  const realRows = await verdicts();
  const realTie = await runTie();
  useTransport(withLibrary(fakeCore()));
  const fake = await changeAll();
  useTransport(fakeResults({ runs: [{ name: "Everyone replied" }, { name: "A third did not", people: 24, unclear: { views: 9, noReply: 9 } }] }));
  const fakeRows = await verdicts();
  useTransport(fakeResults({ runs: [{ name: "Split", people: 4, tied: true }] }));
  const fakeTie = choice((await request("simulations/list", {}))[0]);
  const wrong = [...realRows, ...fakeRows].filter(({ row, results }) => row !== results);
  const different = [...real].filter(([step, answer]) => fake.get(step) !== answer);
  lines.set([
    ...different.map(([step, answer]) => `${step}: core ${answer} | fake ${fake.get(step)}`),
    ...wrong.map(({ name, row, results }) => `${name}: unusable ${row} in the list | ${results} in its results`),
    ...(realTie === fakeTie ? [] : [`a tie: core ${realTie} | fake ${fakeTie}`]),
    `Tie in the list: ${realTie}`,
    `Unusable in the list: core ${realRows.map(({ row }) => row).join(", ")} | fake ${fakeRows.map(({ row }) => row).sort().join(", ")}.`,
    `${real.size} steps compared, ${different.length} differ.`,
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
