/**
 * Makes the same changes on the real core and on a fake one with `withLibrary`, and shows every step after which they say
 * something else about the lists or the app's own runs, for `lists.test.tsx`.
 */
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Current } from "current-native";
import { request, useTransport } from "../../src/api/client";
import type { SimulationStatus } from "../../src/api/types";
import { fakeCore } from "../fake-core";
import { withLibrary } from "../fake-library";

/** How a run on a closed port ends, stopped or on its own, is a matter of moments. */
const stage = (status: SimulationStatus): string => (status === "failed" || status === "cancelled" ? "ended" : status);

/** Every step with what the core `request` reaches now says after it. */
async function changeAll(): Promise<Map<string, string>> {
  const steps = new Map<string, string>();
  let since: string | undefined;
  const read = async (what: string, from = since): Promise<void> => {
    const { version, whole, spaces, simulations } = await request("library/read", { since: from });
    since = version;
    const changed = simulations.map(({ name, status }) => `${name}: ${stage(status)}`);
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
  useTransport(withLibrary(fakeCore()));
  const fake = await changeAll();
  const different = [...real].filter(([step, answer]) => fake.get(step) !== answer);
  lines.set([
    ...different.map(([step, answer]) => `${step}: core ${answer} | fake ${fake.get(step)}`),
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
