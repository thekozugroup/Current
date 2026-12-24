/** What the menus, the sidebar and the tooltips look like as they are used. */
import { expect, test, type App } from "nsh/test";
import { headlessTest } from "../kind";
import { popupsGone } from "../open-fake";
import { pressAndSee, shootStill } from "../shoot";
import { openResults, openRun, TOOLTIP_WAIT } from "./open-results";

const RUN = "Close the street all week";
const ACCENT = "#006fe8ff";

async function openPage(fontScale = 1, colorScheme: "light" | "dark" = "light"): Promise<App> {
  const app = await openResults({ runs: [{ name: RUN }, { name: "Refused", status: "failed", reached: 2, refused: true }] }, { fontScale, colorScheme });
  await openRun(app, RUN);
  return app;
}

const fillOf = (app: App, label: string): string | null | undefined => app.viewStyle(`role:menuitem[${label}]`)?.backgroundColor;
/** The entries of the open menus that Return or a press would take, by their fill. */
const filled = (app: App): string[] =>
  Array.from({ length: app.count("role:menuitem") }, (_, nth) => `role:menuitem >> nth=${nth}`)
    .filter((item) => app.viewStyle(item)?.backgroundColor === ACCENT)
    .map((item) => app.accessibility(item)!.name!);

test("a menu opened with the pointer has no filled row until the pointer or a key is on one, and then only that one", async () => {
  const app = await openPage();
  await app.press("id:page-menu");
  await app.waitFor("role:menuitem[Rename…]");
  expect(filled(app)).toEqual([]);
  await app.hover("role:menuitem[Rename…]");
  await app.waitUntil(() => fillOf(app, "Rename…") === ACCENT);
  expect(filled(app)).toEqual(["Rename…"]);
  await pressAndSee(app, "down");
  await app.waitUntil(() => fillOf(app, "Duplicate") === ACCENT);
  expect(filled(app)).toEqual(["Duplicate"]);
}, 60_000);

test("a menu opened by key has its first row filled", async () => {
  const app = await openPage();
  await pressAndSee(app, "shift+tab");
  await app.keyboard.press("enter");
  await app.waitFor("role:menuitem[Edit Widgets]");
  await app.waitUntil(() => filled(app).join() === "Edit Widgets");
}, 60_000);

test("the row of an open submenu stays marked while an entry of the submenu is filled", async () => {
  const app = await openPage();
  await app.press("id:page-menu");
  await app.waitFor("role:menuitem[Move to Space]");
  const before = fillOf(app, "Move to Space");
  await app.press("role:menuitem[Move to Space]");
  await app.waitFor("role:menuitem[New Space…]");
  await app.hover("role:menuitem[New Space…]");
  await app.waitUntil(() => fillOf(app, "New Space…") === ACCENT);
  expect(filled(app)).toEqual(["New Space…"]);
  expect(fillOf(app, "Move to Space") === before).toBe(false);
  await app.keyboard.press("escape");
  await app.keyboard.press("escape");
  await popupsGone(app);
}, 60_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`the row of an open submenu has white words on the accent only, with the pointer on it and beside it, ${colorScheme}`, async () => {
    const app = await openPage(1, colorScheme);
    const row = "Move to Space";
    const inked = () => app.spanStyle(`role:menuitem[${row}] >> text:${row}`)?.color === "#ffffffff";
    await app.press("id:page-menu");
    await app.press(`role:menuitem[${row}]`);
    await app.waitFor("role:menuitem[New Space…]");
    await app.hover("role:menuitem[New Space…]");
    await app.waitUntil(() => fillOf(app, row) !== ACCENT);
    expect(inked()).toBe(false);
    await app.hover(`role:menuitem[${row}]`);
    await app.waitUntil(() => fillOf(app, row) === ACCENT);
    expect(inked()).toBe(true);
    expect(app.shows("role:menuitem[New Space…]")).toBe(true);
    await shootStill(app, `submenu-open-${colorScheme}`);
  }, 60_000);
}

headlessTest("the step from a space to its simulations is as wide in larger text", async () => {
  const step = async (fontScale: number): Promise<number> => {
    const app = await openPage(fontScale);
    return app.layout(`role:tree >> text:${RUN}`)!.x - app.layout("role:tree >> text:Harbour district")!.x;
  };
  const usual = await step(1);
  expect((await step(1.3)) >= usual).toBe(true);
}, 60_000);

test("“New simulation” has the whole row while its shortcut is not shown", async () => {
  const app = await openPage(1.3);
  const row = "id:sidebar-new-simulation";
  const name = `${row} >> text:New simulation`;
  await app.hover("id:page-menu");
  await app.waitUntil(() => app.layout(name)!.x + app.layout(name)!.width >= app.layout(row)!.x + app.layout(row)!.width - 9);
  expect(app.layout(name)!.clipped).toBe(false);
}, 60_000);

test("what a mark in the sidebar tells starts at the mark, so that it stays inside the window", async () => {
  const app = await openPage();
  const mark = "role:tree >> role:image[/^Failed: /]";
  await app.hover(mark);
  await app.wait(TOOLTIP_WAIT);
  const told = "text:/^Failed: /";
  await app.waitFor(told);
  expect(app.layout(told)!.x >= app.layout(mark)!.x).toBe(true);
}, 60_000);

test("the dialog for a new space says what a space is for", async () => {
  const app = await openPage();
  await app.press("role:button[New space]");
  await app.waitFor("role:dialog[New space] >> text:A space holds simulations that belong together.");
}, 60_000);
