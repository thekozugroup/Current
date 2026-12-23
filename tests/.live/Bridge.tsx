/** Sends a few requests through the real bridge and shows what came back, for `core.test.tsx`. */
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { type ApiError, request } from "../../src/api/client";

const lines = signal<string[]>([]);
const show = (line: string): void => lines.set([...lines(), line]);

async function ask(): Promise<void> {
  const info = await request("app/info");
  show(`folder ${info.dataDir}`);
  const sample = await request("app/sample/load");
  const spaces = await request("spaces/list");
  show(`spaces ${spaces.filter((space) => space.id === sample.spaceId).length}`);
  const simulations = await request("simulations/list", {});
  show(`simulations ${simulations.filter((one) => one.id === sample.simulationId).length}`);
  const results = await request("simulations/results", { id: sample.simulationId });
  show(`results ${results === null ? "none" : "ready"}`);
  await request("simulations/get", { id: "missing" }).catch((error: ApiError) => show(`missing ${error.code}`));
  await request("spaces/create", { name: "" }).catch((error: ApiError) =>
    show(`invalid ${error.code} ${error.fields.map((field) => field.field).join()}`),
  );
  show("finished");
}

void ask().catch((error: ApiError) => show(`failed ${error.code} ${error.message}`));

mount(() => (
  <Window id="main">
    {() => (
      <View class="p-4">
        <Each of={lines()}>{(line) => <Text>{line()}</Text>}</Each>
      </View>
    )}
  </Window>
));
