/** The work behind the rows of the sidebar, whose lists change every two seconds while a run goes on. */
import { expect, test } from "nsh/test";
import { useTransport } from "../src/api/client";
import type { Library, SimulationSummary, Space } from "../src/api/types";
import { partsInSpace } from "../src/shell/names";
import { createTreeRows } from "../src/shell/tree-rows";
import { refreshLibrary } from "../src/state/library";

const EACH = 40;
// Newest first, as the engine lists them.
const one = (space: string, nth: number, more: Partial<SimulationSummary> = {}): SimulationSummary =>
  ({ id: `${space}${nth}`, spaceId: space, name: `Close the street for ${nth} days`, status: "running", createdAt: new Date(Date.UTC(2026, 0, 1, 0, EACH - nth)).toISOString(), ...more }) as SimulationSummary;
const ofSpace = (space: string): SimulationSummary[] => Array.from({ length: EACH }, (_, nth) => one(space, nth));

test("a change to one simulation is work for its row, and names are compared when a name changes", async () => {
  let version = 0;
  let news: Partial<Library> = { whole: true, spaces: ["a", "b"].map((id) => ({ id, name: id }) as Space), simulations: [...ofSpace("a"), ...ofSpace("b")] };
  useTransport(async () => JSON.stringify({ version: `v${++version}`, whole: false, spaces: null, simulations: [], ...news }));
  const change = async (simulations: SimulationSummary[]): Promise<void> => {
    news = { simulations };
    await refreshLibrary();
  };
  await refreshLibrary();

  /** How many names each comparison was given. */
  const compared: number[] = [];
  const rows = createTreeRows((names) => {
    compared.push(names.length);
    return partsInSpace(names);
  });
  const look = () =>
    ["a", "b"].flatMap((space) => rows.namesIn(space).map(({ id, name }) => ({ simulation: rows.simulation(id), parts: rows.parts(space, name) })));

  const first = look();
  const listed = rows.namesIn("a");
  expect(compared).toEqual([EACH, EACH]);
  expect(first.length).toBe(2 * EACH);
  expect(first.every(({ parts }) => parts?.end.endsWith("days"))).toBe(true);

  // A run got further: every row but its own shows what it showed, and the tree has the same list.
  await change([one("a", 3, { revision: 2 })]);
  const second = look();
  expect(compared.length).toBe(2);
  expect(second.filter(({ simulation }, at) => simulation !== first[at]?.simulation).length).toBe(1);
  expect(second.every(({ parts }, at) => parts === first[at]?.parts)).toBe(true);
  expect(rows.namesIn("a") === listed).toBe(true);

  // A new name is news for its space only.
  await change([one("b", 3, { name: "Close the street at night" })]);
  expect(look().map(({ parts }) => parts?.end)).toContain("at night");
  expect(compared).toEqual([EACH, EACH, EACH]);

  // So is a simulation that moved, for both of its spaces.
  await change([one("a", 5, { spaceId: "b" })]);
  look();
  expect(compared).toEqual([EACH, EACH, EACH, EACH - 1, EACH + 1]);
});
