/** Where the keyboard goes: what scrolls a page that is only read, and what has the focus once a control is gone. */
import { describe, expect, test, type App } from "nsh/test";
import { windowTest } from "../kind";
import { popupsGone } from "../open-fake";
import { pressAndSee, still } from "../shoot";
import { type FakeRun, SPACE } from "./fake-results";
import { LONG_RUN } from "./long-names";
import { openResults, openRun, said, tabToGraph } from "./open-results";

const RUN = "Close the street all week";
const GOING: FakeRun = { name: "Halfway", status: "running", reached: 3 };
const STOPPED: FakeRun = { name: "Broken off", status: "cancelled", reached: 2 };
/** What the tooltips of these end in. */
const STOP = "Ctrl+.";
const DUPLICATE = "Ctrl+D";
const EXPORT = "Ctrl+E";
const low = { width: 1180, height: 560 };

/** Presses each of the keys that scroll, and holds that `text` moves by it. */
async function scrollsByKey(app: App, text: string): Promise<void> {
  // The systems scroll what is under the pointer. Here it is over the sidebar.
  await app.hover("id:sidebar-new-simulation");
  const top = () => app.layout(text)!.y;
  const start = top();
  await app.keyboard.press("pagedown");
  await app.waitUntil(() => top() < start - 100);
  await app.keyboard.press("pageup");
  await app.waitUntil(() => top() === start);
  await app.keyboard.press("down");
  await app.waitUntil(() => top() < start);
  await app.keyboard.press("up");
  await app.waitUntil(() => top() === start);
  await app.keyboard.press("end");
  await app.waitUntil(() => top() < start - 100);
  await app.keyboard.press("home");
  await app.waitUntil(() => top() === start);
}

describe("the keys scroll", () => {
  const question = "id:setup-summary >> role:header[Question]";
  async function openSetup(): Promise<App> {
    const app = await openResults({ runs: [{ name: RUN }, { name: "At weekends" }], size: low });
    await openRun(app, RUN);
    await app.press("id:page-menu");
    await app.press("role:menuitem[Show Setup]");
    await app.waitFor(question);
    return app;
  }

  test("a setup that is only read", async () => {
    await scrollsByKey(await openSetup(), question);
  }, 60_000);

  test("no setup while they move through a menu or the sidebar", async () => {
    const app = await openSetup();
    const start = app.layout(question)!.y;
    await app.rightClick("role:tree >> text:At weekends");
    await app.waitFor("role:menuitem[Rename]");
    for (const key of ["down", "down", "end"]) await pressAndSee(app, key);
    await app.keyboard.press("escape");
    await popupsGone(app);
    expect(app.layout(question)!.y).toBe(start);
    await app.press("role:treeitem[At weekends]");
    await app.waitFor("id:widget-grid");
    await app.keyboard.press("up");
    await app.waitFor(`role:header[${RUN}]`);
  }, 60_000);

  test("a person's details while the focus is in them, and not from the graph", async () => {
    const app = await openResults({ runs: [{ name: RUN }], size: low });
    await openRun(app, RUN, "Simulation");
    await app.press("text:People");
    await app.press("role:button[/^Bram Berg, /]");
    const facts = "id:person-details >> text:/^\\d+ years old/";
    await app.waitFor("id:person-details");
    await app.waitFor(facts);
    await scrollsByKey(app, facts);
    await app.keyboard.press("escape");
    await app.waitFor("id:person-details", { state: "gone" });
    // The arrows of the graph choose somebody, whose details stay at the start.
    await tabToGraph(app);
    await app.waitFor(facts);
    const start = app.layout(facts)!.y;
    const first = said(app);
    await app.keyboard.press("down");
    await app.waitUntil(() => said(app) !== first);
    expect(app.layout(facts)!.y).toBe(start);
  }, 60_000);
});

/** Goes back by Tab from the page to the control of its title bar whose tooltip ends in `tip`. */
async function goTo(app: App, tip: string): Promise<void> {
  for (let steps = 0; app.texts().at(-1) !== tip && steps < 40; steps += 1) await pressAndSee(app, "shift+tab");
  expect(app.texts().at(-1)).toBe(tip);
}

async function pressByKey(app: App, tip: string): Promise<void> {
  await goTo(app, tip);
  await app.keyboard.press("enter");
}

/** Holds that the page's menu has the focus, whose entries nothing else opens. */
async function onPageMenu(app: App, item: string): Promise<void> {
  await app.keyboard.press("enter");
  await app.waitFor(`role:menuitem[${item}]`);
}

/** Holds that the page itself has the focus: the last stop of its title bar, its menu, is before it. */
async function onPage(app: App, item: string): Promise<void> {
  // Until the page is drawn, the key would go to what is still there of the last one.
  await still(app);
  await pressAndSee(app, "shift+tab");
  await onPageMenu(app, item);
}

describe("the focus goes on", () => {
  test("to the page's menu from Stop, and from Run again", async () => {
    const app = await openResults({ runs: [GOING] });
    await openRun(app, GOING.name);
    await pressByKey(app, STOP);
    await app.waitFor("id:stop-run-action");
    await app.press("id:stop-run-action");
    await app.waitFor("role:button[Stop…]", { state: "gone" });
    await app.waitFor("id:stop-run", { state: "gone" });
    await onPageMenu(app, "Edit Setup");
    await app.keyboard.press("escape");
    await popupsGone(app);
    // It has no tooltip. Export is after it.
    await goTo(app, EXPORT);
    await pressAndSee(app, "shift+tab");
    await app.keyboard.press("enter");
    await app.press("role:button[Delete and run]");
    await app.waitFor("role:button[Stop…]");
    await app.waitFor("role:button[Delete and run]", { state: "gone" });
    await onPageMenu(app, "Show Setup");
  }, 60_000);

  test("nowhere when the question is let go", async () => {
    const app = await openResults({ runs: [GOING] });
    await openRun(app, GOING.name);
    await pressByKey(app, STOP);
    await app.press("role:button[Keep running]");
    await app.waitFor("id:stop-run", { state: "gone" });
    await app.keyboard.press("enter");
    await app.waitFor("id:stop-run");
  }, 60_000);

  test("nowhere at the end of a run that was asked about before", async () => {
    const app = await openResults({ runs: [{ ...GOING, pace: 1 }] });
    await openRun(app, GOING.name);
    await pressByKey(app, STOP);
    await app.press("role:button[Keep running]");
    await app.waitFor("id:stop-run", { state: "gone" });
    // On the views of the simulation, which stay.
    await pressAndSee(app, "shift+tab");
    await app.waitFor("role:button[Stop…]", { state: "gone", timeout: 40_000 });
    await app.keyboard.press("right");
    await app.waitFor("id:agent-graph");
  }, 60_000);

  test("from Duplicate to the copy", async () => {
    const app = await openResults({ runs: [{ name: RUN }] });
    await openRun(app, RUN);
    await pressByKey(app, DUPLICATE);
    await app.waitFor("id:setup-question");
    await still(app);
    await pressAndSee(app, "tab");
    await app.keyboard.press("enter");
    // The first field of the form, the space.
    await app.waitFor(`role:option[${SPACE}]`);
  }, 60_000);

  test("from “Back to results” to the results", async () => {
    const app = await openResults({ runs: [{ name: RUN }] });
    await openRun(app, RUN);
    await app.press("id:page-menu");
    await app.press("role:menuitem[Show Setup]");
    await app.waitFor("id:setup-summary");
    await pressByKey(app, "Back to results");
    await app.waitFor("id:widget-grid");
    await onPage(app, "Edit Widgets");
  }, 60_000);

  /** The settings, opened by key from a control of the page. Their one stop before the page is the way back. */
  async function toSettings(): Promise<App> {
    const app = await openResults({ runs: [{ name: RUN }] });
    await openRun(app, RUN);
    await goTo(app, DUPLICATE);
    await app.keyboard.press("mod+,");
    await app.waitFor("role:tab[Endpoints]");
    await still(app);
    await pressAndSee(app, "shift+tab");
    expect(app.texts().at(-1)).toBe("Back");
    return app;
  }

  test("to the settings, and from their way back to the page before", async () => {
    const app = await toSettings();
    await app.keyboard.press("enter");
    await app.waitFor("id:widget-grid");
    await onPage(app, "Edit Widgets");
  }, 60_000);

  test("to the page before the settings from Escape", async () => {
    const app = await toSettings();
    await app.keyboard.press("escape");
    await app.waitFor("id:widget-grid");
    await onPage(app, "Edit Widgets");
  }, 60_000);

  test("from a control of one view to the other view", async () => {
    const app = await openResults({ runs: [{ name: RUN }] });
    await openRun(app, RUN, "Simulation");
    await app.press("id:show-setup");
    await app.press("id:back-to-results");
    await app.waitFor("id:show-setup");
    // The first stop of this view is in it.
    await still(app);
    await pressAndSee(app, "tab");
    await app.keyboard.press("mod+1");
    await app.waitFor("id:widget-grid");
    await onPage(app, "Edit Widgets");
    await app.keyboard.press("escape");
    await popupsGone(app);
    for (let steps = 0; steps < 2; steps += 1) await pressAndSee(app, "tab");
    await app.keyboard.press("mod+2");
    await app.waitFor("id:agent-graph");
    await onPage(app, "Show Setup");
  }, 60_000);

  test("nowhere from the sidebar and from the names of the views, which stay", async () => {
    const app = await openResults({ runs: [{ name: RUN }, STOPPED] });
    await openRun(app, RUN);
    await goTo(app, DUPLICATE);
    await pressAndSee(app, "shift+tab");
    await app.keyboard.press("mod+2");
    await app.waitFor("id:agent-graph");
    await still(app);
    // The name of the Overview has the focus still.
    await app.keyboard.press("enter");
    await app.waitFor("id:widget-grid");
    // Into the page, past the title bar.
    for (let steps = 0; steps < 5; steps += 1) await pressAndSee(app, "tab");
    await app.press(`role:treeitem[${STOPPED.name}]`);
    await app.waitFor(`role:header[${STOPPED.name}]`);
    await app.keyboard.press("mod+2");
    await app.waitFor("id:agent-graph");
    await still(app);
    await app.keyboard.press("up");
    await app.waitFor(`role:header[${RUN}]`);
  }, 60_000);

  // Headless, a press on the page takes the focus off the sidebar.
  windowTest("nowhere from the sidebar after a press on the page, which leaves the focus there", async () => {
    const app = await openResults({ runs: [{ name: RUN }, STOPPED, { name: "Third" }] });
    await app.press(`role:treeitem[${RUN}]`);
    await app.waitFor("id:widget-grid");
    await still(app);
    await app.drag("text:/^Statement: /", { y: 1 });
    for (const name of [STOPPED.name, "Third"]) {
      await still(app);
      await app.keyboard.press("down");
      await app.waitFor(`role:header[${name}]`);
    }
  }, 60_000);

  // Headless, a press on the page takes the focus off the sidebar.
  windowTest("nowhere from the sidebar into the settings and out again with Escape, after presses on the page", async () => {
    const app = await openResults({ runs: [{ name: RUN }] });
    await app.press(`role:treeitem[${RUN}]`);
    await app.waitFor("id:widget-grid");
    await still(app);
    await app.drag("text:/^Statement: /", { y: 1 });
    await app.press("role:button[Settings]");
    await app.waitFor("role:tab[General]");
    await still(app);
    // No row is chosen while the settings are open, so this begins at the first, the space.
    await app.keyboard.press("down");
    await app.waitFor(`role:header[${SPACE}]`);
    await app.press("role:button[Settings]");
    await app.press("role:tab[General]");
    await still(app);
    await app.keyboard.press("escape");
    await app.waitFor("role:tab[General]", { state: "gone" });
    await still(app);
    await app.keyboard.press("down");
    await app.waitFor(`role:header[${RUN}]`);
  }, 60_000);

  test("to the other view from a control of the one that a press on the tabs has left", async () => {
    const app = await openResults({ runs: [{ name: RUN }] });
    await openRun(app, RUN);
    await goTo(app, "Ctrl+1");
    // Into the page, past the title bar.
    for (let steps = 0; steps < 5; steps += 1) await pressAndSee(app, "tab");
    await app.press("role:tab[Simulation]");
    await app.waitFor("id:agent-graph");
    await onPage(app, "Show Setup");
  }, 60_000);

  describe("from a name in the title bar", () => {
    const longSpace = "What people around the harbour think";
    /** A window so wide that it shows the name of the space, with the focus on `name`, reached from the sidebar. Both are cut, which makes them stops. */
    async function onName(name: string): Promise<App> {
      const app = await openResults({ runs: [{ name: LONG_RUN }], size: { width: 1500, height: 780 } });
      await app.rightClick(`role:tree >> text:${SPACE}`);
      await app.press("role:menuitem[Rename]");
      await app.clear("id:rename-field");
      await app.type("id:rename-field", longSpace);
      await app.submit("id:rename-field");
      await app.waitFor(`role:header[${longSpace}]`);
      await openRun(app, LONG_RUN);
      await app.press(`role:treeitem[${LONG_RUN}]`);
      await still(app);
      for (let steps = 0; app.texts().at(-1) !== name && steps < 10; steps += 1) await pressAndSee(app, "tab");
      expect(app.texts().at(-1)).toBe(name);
      return app;
    }

    for (const [what, name] of [["the space", longSpace], ["the simulation", LONG_RUN]] as const) {
      test(`of ${what} to the page once it is gone`, async () => {
        const app = await onName(name);
        await app.keyboard.press("mod+,");
        await app.waitFor("role:tab[Endpoints]");
        await still(app);
        // The way back is the last stop before the page.
        await pressAndSee(app, "shift+tab");
        expect(app.texts().at(-1)).toBe("Back");
      }, 60_000);
    }

    // Headless, a press on the page takes the focus off the name.
    windowTest("nowhere while it stays, also after a press on the page", async () => {
      const app = await onName(LONG_RUN);
      await app.drag("text:/^Statement: /", { y: 1 });
      await app.keyboard.press("mod+2");
      await app.waitFor("id:agent-graph");
      await still(app);
      await pressAndSee(app, "tab");
      expect(app.texts().at(-1)).toBe("Ctrl+2");
    }, 60_000);
  });

  // Headless, the edge is no stop.
  windowTest("nowhere from the edge that resizes the sidebar", async () => {
    const app = await openResults({ runs: [{ name: RUN }] });
    await openRun(app, RUN);
    await goTo(app, "Ctrl+1");
    // The title is whole, so the edge is the stop before.
    await pressAndSee(app, "shift+tab");
    const width = () => app.layout("role:navigation")!.width;
    const before = width();
    await app.keyboard.press("mod+,");
    await app.waitFor("role:tab[Endpoints]");
    await still(app);
    await app.keyboard.press("right");
    await app.waitUntil(() => width() > before);
  }, 60_000);

  for (const [kind, name, item] of [["simulation", STOPPED.name, "Edit Setup"], ["space", SPACE, "New Simulation"]] as const) {
    test(`to the ${kind} that the search found, from a control that is gone`, async () => {
      const app = await openResults({ runs: [{ name: RUN }, STOPPED] });
      await openRun(app, RUN);
      await goTo(app, DUPLICATE);
      await app.keyboard.press("mod+k");
      await app.type("id:search-field", name);
      await app.waitFor(`role:option[/^${name}/]`);
      await app.keyboard.press("enter");
      await app.waitFor(`role:header[${name}]`);
      await app.waitFor("id:search-field", { state: "gone" });
      await onPage(app, item);
    }, 60_000);
  }
});
