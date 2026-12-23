/** The lists of the shell: they are read again and again, so an answer without news must cost next to nothing. */
import { expect, test } from "nsh/test";
import { useTransport } from "../src/api/client";
import type { Library, SimulationSummary } from "../src/api/types";
import { refreshLibrary, simulations, spaces } from "../src/state/library";

const one = (id: number, name = `Simulation ${id}`): SimulationSummary =>
  ({ id: `s${id}`, name, status: "draft", createdAt: new Date(Date.UTC(2026, 0, 1, 0, id)).toISOString() }) as SimulationSummary;
const names = (): string[] => simulations().map(({ name }) => name);

test("reads only what changed, and leaves what did not change as it is", async () => {
  const asked: unknown[] = [];
  let answer: Library = { version: "a", whole: true, spaces: [], simulations: Array.from({ length: 2_000 }, (_, nth) => one(2_000 - nth)) };
  useTransport(async (_, body) => {
    asked.push(JSON.parse(body));
    return JSON.stringify(answer);
  });
  await refreshLibrary();
  const [list, first, spaceList] = [simulations(), simulations()[0], spaces()];
  expect(list.length).toBe(2_000);

  answer = { version: "a", whole: false, spaces: null, simulations: [] };
  await refreshLibrary();
  expect(asked).toEqual([{ since: null }, { since: "a" }]);
  // The same lists, so nothing that shows them runs again.
  expect([simulations() === list, spaces() === spaceList]).toEqual([true, true]);

  answer = { version: "b", whole: false, spaces: null, simulations: [one(2_001, "New"), one(1_999, "Renamed")] };
  await refreshLibrary();
  expect(names().slice(0, 4)).toEqual(["New", "Simulation 2000", "Renamed", "Simulation 1998"]);
  expect(simulations()[1] === first).toBe(true);
  expect(simulations().length).toBe(2_001);

  // The sample's simulation is older than most.
  answer = { version: "b2", whole: false, spaces: null, simulations: [one(0, "Oldest")] };
  await refreshLibrary();
  expect(names().at(-1)).toBe("Oldest");

  answer = { version: "c", whole: true, spaces: null, simulations: [one(7)] };
  await refreshLibrary();
  expect(names()).toEqual(["Simulation 7"]);
  expect(asked.at(-1)).toEqual({ since: "b2" });
});
