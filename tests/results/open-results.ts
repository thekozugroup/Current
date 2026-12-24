import { open, type App, type OpenOptions } from "nsh/test";
import type { RouteName } from "../../src/api/types";
import { type Widget, writeLayout } from "../../src/pages/simulation/dashboard/layout";
import { SPACE } from "./fake-results";
import type { ResultsSetting } from "./FakeResultsApp";

/** A clock that only the tests move, so how fast the computer is changes nothing. */
const clock = { time: new Date("2026-01-20T09:00:00Z") };

/** Opens the app on simulations with results, on the page of their space. */
export async function openResults(setting: ResultsSetting = {}, options: OpenOptions = {}): Promise<App> {
  const size = setting.size ?? { width: 1180, height: 780 };
  const app = await open("./FakeResultsApp.tsx", {
    platform: "linux",
    ...size,
    clock,
    ...options,
    storage: { "test.setting": JSON.stringify({ size, ...setting }), ...options.storage },
  });
  await app.press(`role:treeitem[${SPACE}]`);
  await app.waitFor(`role:header[${SPACE}]`);
  return app;
}

/** Opens a simulation from the table of its space, on one of its views. */
export async function openRun(app: App, name: string, tab: "Overview" | "Simulation" = "Overview"): Promise<void> {
  await app.press(`role:button[Open ${name}]`);
  await app.waitFor("role:tabpanel");
  if (tab === "Simulation") await app.press("role:tab[Simulation]");
}

/** What the app stores for a person who arranged their widgets like this. */
export const storedLayout = (widgets: readonly Widget[]): Record<string, string> => ({ "dashboard.layout": JSON.stringify(writeLayout(widgets)) });

/** The size of the window on a page that scrolls, by the scrolling part, which reaches its corner. A small screen makes it smaller than was asked for. */
export function windowOf(app: App, page: string): { width: number; height: number } {
  const { x, y, width, height } = app.layout(page)!;
  return { width: Math.round(x + width), height: Math.round(y + height) };
}

/** The texts that a widget draws past its own edge. Headless only: a platform takes seconds to say where every text is. */
export function pastTheirWidget(app: App, widgets: readonly string[]): string[] {
  return widgets.flatMap((id) => {
    const card = app.layout(`id:widget-${id}`)!;
    return Array.from({ length: app.count(`id:widget-${id} >> text:/./`) }, (_, nth) => app.layout(`id:widget-${id} >> text:/./ >> nth=${nth}`)!)
      .filter((text) => text.y + text.height > card.y + card.height || text.x < card.x || text.x + text.width > card.x + card.width + 0.5)
      .map(({ x, y }) => `${id} at ${x}, ${y}`);
  });
}

/** How often each route was asked for since the app opened. */
export const requestsOf = (app: App): Partial<Record<RouteName, number>> =>
  JSON.parse(app.storage()["test.requests"] ?? "{}") as Partial<Record<RouteName, number>>;

/** Waits until the graph shows a point of the run, by its name: "First answers", "Round 3", "Final poll". */
export const atPoint = (app: App, name: string): Promise<void> =>
  app.waitUntil(() => app.accessibility("id:frame-name")?.name === name);

/** Longer than the pointer has to rest before a tooltip shows. For a test that there is none. */
export const TOOLTIP_WAIT = 1_200;

/** What the graph says of who is selected. */
export const said = (app: App): string => app.accessibility("id:agent-graph")?.value ?? "";
/** Whether `reached` comes about soon after a key. A key that went elsewhere changes nothing, which only its absence tells. */
export const comes = (app: App, reached: () => boolean): Promise<boolean> =>
  app.waitUntil(reached, { timeout: 500 }).then(() => true, () => false);
/** Goes to the graph by key, backwards from the field beside it, and to a person in it. */
export async function tabToGraph(app: App): Promise<void> {
  await app.press("text:People");
  // The switch between the lists is one stop or two, by platform. No arrow before the graph, which could move the focus.
  for (let stops = 2; stops < 6; stops++) {
    await app.type("id:find-person", "a");
    await app.clear("id:find-person");
    for (let step = 0; step < stops; step++) await app.keyboard.press("shift+tab");
    await app.keyboard.press("down");
    if (await comes(app, () => said(app) !== "Nobody selected")) break;
  }
  await app.waitFor("id:person-details");
}
