/** The application menu as the system gets it. Headless only: there the test takes the system's place and keeps what it is given. */
import { expect, type App } from "nsh/test";
import { headlessTest } from "../kind";
import { openResults, openRun, requestsOf } from "./open-results";

interface Item {
  label?: string;
  disabled?: boolean;
  submenu?: Item[];
}

const RUNS = [{ name: "Close the street all week" }, { name: "Close the street at weekends" }];
const GOING = "Close it with loading bays";

/** The app, and every menu it handed to the system so far. */
async function openWithMenus(going: boolean): Promise<{ app: App; menus: Item[][] }> {
  const menus: Item[][] = [];
  const runs = going ? [...RUNS, { name: GOING, status: "running" as const, reached: 3, pace: 10 }] : RUNS;
  const app = await openResults({ runs }, { modules: { "nsh/desktop": { "Menu.setApplicationMenu": (menu: Item[]) => void menus.push(menu) } } });
  return { app, menus };
}
const simulationMenu = (menus: Item[][]): Item[] => menus.at(-1)!.find(({ label }) => label === "Simulation")!.submenu!;
const labels = (items: Item[]): string[] => items.filter(({ disabled }) => !disabled).flatMap(({ label }) => label ?? []);

for (const name of [RUNS[0]!.name, GOING]) {
  headlessTest(`is not handed over again on the page of ${name} while a run goes on and nothing in it changes`, async () => {
    const { app, menus } = await openWithMenus(true);
    await openRun(app, name);
    const reads = (): number => requestsOf(app)["simulations/list"] ?? 0;
    const readAgain = async (times: number): Promise<void> => {
      const before = reads();
      await app.waitUntil(() => reads() >= before + times, { timeout: 40_000 });
    };
    await readAgain(1);
    const sent = menus.length;
    expect(sent > 0).toBe(true);
    await readAgain(5);
    expect(menus.length).toBe(sent);
  }, 60_000);
}

headlessTest("follows what can be done on the page", async () => {
  const { app, menus } = await openWithMenus(true);
  expect(labels(simulationMenu(menus))).toEqual([]);
  await openRun(app, GOING);
  await app.waitUntil(() => labels(simulationMenu(menus)).includes("Stop…"));
  await app.press(`role:treeitem[${RUNS[0]!.name}]`);
  await app.waitUntil(() => !labels(simulationMenu(menus)).includes("Stop…"));
}, 60_000);

/** What the page's menu has alone: what is about the page itself, and names, which are changed where they stand. */
const ONLY_ON_THE_PAGE = ["Edit Widgets", "Show Setup", "Rename…", "Move to Space"];

headlessTest("offers for a finished simulation what the page's menu does", async () => {
  const { app, menus } = await openWithMenus(false);
  await openRun(app, RUNS[0]!.name);
  await app.press("id:page-menu");
  await app.waitFor("role:menuitem[Edit Widgets]");
  const onPage = Array.from({ length: app.count("role:menuitem") }, (_, nth) => app.accessibility(`role:menuitem >> nth=${nth}`)!.name!);
  expect(ONLY_ON_THE_PAGE.filter((label) => !onPage.includes(label))).toEqual([]);
  expect(labels(simulationMenu(menus))).toEqual(onPage.filter((label) => !ONLY_ON_THE_PAGE.includes(label)));
}, 60_000);
