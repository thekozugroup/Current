/** What the widgets of the Overview do, on the fake of `fake-results.ts`. */
import { expect, test, type App } from "nsh/test";
import { defaultFor, readLayout, sizesOf, type Widget, widgetId } from "../../src/pages/simulation/dashboard/layout";
import type { FakeRun } from "./fake-results";
import { openResults, openRun, storedLayout, TOOLTIP_WAIT } from "./open-results";
import { popupsGone } from "../open-fake";

const full: FakeRun = { name: "Close the street all week" };
const tall = { width: 1180, height: 2400 };
/** What the grid of five columns at this width holds: the default until something is changed. */
const kept = (app: App) => (readLayout(JSON.parse(app.storage()["dashboard.layout"] ?? "null")) ?? defaultFor(5)).map((widget) => `${widgetId(widget)} ${widget.size}`);

/** Opens a widget's menu and chooses `item` from it. */
async function choose(app: App, widget: string, item: string): Promise<void> {
  await app.press(`id:more-${widget}`);
  await app.press(`text:${item}`);
  await popupsGone(app);
}

async function openDashboard(runs: FakeRun[] = [full], storage: Record<string, string> = {}): Promise<App> {
  const app = await openResults({ runs, size: tall }, { storage });
  await openRun(app, runs[0].name);
  await app.waitFor("id:widget-support");
  return app;
}

async function openDashboardOf(layout: readonly Widget[]): Promise<App> {
  const app = await openResults({ runs: [full], size: tall }, { storage: storedLayout(layout) });
  await openRun(app, full.name);
  await app.waitFor("id:widget-grid");
  return app;
}

test("a widget opens its detail, which tells on request how the number is measured, and closes again", async () => {
  const app = await openDashboard();
  await app.press("id:open-support");
  await app.waitFor("id:widget-detail >> role:header[Support]");
  await app.waitFor("id:widget-detail >> role:button[How this is measured]");
  expect(app.shows("id:widget-detail >> text:/^People whose view is above/")).toBe(false);
  await app.press("id:widget-detail >> role:button[How this is measured]");
  await app.waitFor("id:widget-detail >> text:/^People whose view is above/");
  await app.waitFor("id:widget-detail >> role:link[How the numbers are calculated]");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("id:open-report");
  await app.waitFor("id:widget-detail >> text:Recommendations");
  expect(app.shows("text:How this is measured")).toBe(false);
  await app.press("role:button[Export report…]");
  await app.waitUntil(() => "test.saved" in app.storage());
}, 120_000);

test("a widget is called by its name and its figure", async () => {
  const app = await openDashboard();
  expect(/^Support, \d+%, \d+ of 28, (Up|Down|No)/.test(app.accessibility("id:open-support")?.name ?? "")).toBe(true);
}, 120_000);

test("the menu changes the size, the order and what is there, and all of it is kept", async () => {
  const app = await openDashboard();
  const place = kept(app).indexOf("agreement small");
  const before = app.layout("id:widget-agreement")!;
  await choose(app, "agreement", "Medium");
  await app.waitFor("id:widget-agreement >> text:First answers");
  const after = app.layout("id:widget-agreement")!;
  expect(after.width > before.width * 2 && Math.abs(after.height - before.height) <= 1).toBe(true);
  await choose(app, "agreement", "Move Later");
  await app.waitUntil(() => kept(app)[place + 1] === "agreement medium");
  await choose(app, "agreement", "Move Earlier");
  await app.waitUntil(() => kept(app)[place] === "agreement medium");
  await choose(app, "tone", "Remove Widget");
  await app.waitFor("id:widget-tone", { state: "gone" });

  const again = await openDashboard([full], app.storage());
  await again.waitFor("id:widget-agreement >> text:First answers");
  expect(again.shows("id:widget-tone")).toBe(false);
}, 120_000);

test("edit mode removes, adds, takes back and starts over", async () => {
  const app = await openDashboard();
  const start = kept(app);
  await app.press("id:edit-widgets");
  await app.waitFor("id:widget-gallery");
  await app.press("id:remove-tone");
  await app.waitFor("id:add-tone");
  await app.press("role:button[Undo]");
  await app.waitFor("id:widget-tone");
  expect(kept(app)).toEqual(start);
  await app.press("role:button[Redo]");
  await app.waitFor("id:widget-tone", { state: "gone" });
  await app.waitFor("id:add-tone");
  await app.press("id:add-tone");
  await app.waitFor("id:widget-tone");
  expect(kept(app).at(-1)).toBe("tone medium");
  await app.press("role:button[Reset to default…]");
  await app.waitFor("role:button[Reset]");
  await app.press("role:button[Reset]");
  await app.waitUntil(() => kept(app).join() === start.join());
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-gallery", { state: "gone" });
}, 120_000);

test("a reset can be taken back only until editing is done, so Return leaves the widgets as they are", async () => {
  const app = await openDashboard();
  await app.press("id:edit-widgets");
  await app.waitFor("id:remove-tone");
  await app.press("id:remove-tone");
  await app.waitFor("id:add-tone");
  const own = kept(app);
  const ask = async () => {
    await app.press("role:button[Reset to default…]");
    await app.waitFor("role:button[Reset]");
    await app.waitFor("text:/Undo works until you press Done\\.$/");
  };
  await ask();
  await app.keyboard.press("enter");
  await app.waitFor("role:button[Reset]", { state: "gone" });
  expect(kept(app)).toEqual(own);
  await ask();
  await app.press("role:button[Reset]");
  await app.waitFor("id:widget-tone");
  await app.waitFor("role:button[Reset]", { state: "gone" });
  await app.press("role:button[Undo]");
  await app.waitFor("id:widget-tone", { state: "gone" });
  expect(kept(app)).toEqual(own);
  await app.press("role:button[Redo]");
  await app.waitFor("id:widget-tone");
  await app.press("role:button[Done]");
  await app.waitFor("id:edit-bar", { state: "gone" });
  await app.press("id:edit-widgets");
  await app.waitFor("id:edit-bar");
  expect(app.enabled("role:button[Undo]")).toBe(false);
}, 120_000);

test("dragging puts a widget before or after another", async () => {
  const row = (["support", "sentiment", "agreement", "changed"] as const).map((kind) => ({ kind, size: "small" as const, outcome: null }));
  const app = await openDashboardOf(row);
  await app.press("id:edit-widgets");
  await app.waitFor("id:remove-support");
  const { width } = app.layout("id:widget-support")!;
  await app.drag("id:widget-support", { x: Math.round(2 * (width + 16) + width * 0.3), y: 4 });
  await app.waitUntil(() => kept(app)[2] === "support small");
  expect(kept(app).slice(0, 3)).toEqual(["sentiment small", "agreement small", "support small"]);
}, 120_000);

test("Add widget goes to the widgets that can be added", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.waitFor("id:edit-widgets");
  await app.press("id:page-menu");
  await app.press("text:Edit Widgets");
  await popupsGone(app);
  await app.waitFor("id:remove-support");
  await app.press("id:remove-support");
  await app.waitFor("id:add-support");
  const bottom = (selector: string) => {
    const { y, height } = app.layout(selector)!;
    return y + height;
  };
  expect(bottom("id:widget-gallery") > 780).toBe(true);
  await app.press("role:button[Add widget]");
  await app.waitUntil(() => bottom("id:add-support") <= 780);
  expect(app.accessibility("id:add-support")?.name).toBe("Add Support");
  await app.press("id:add-support");
  await app.waitFor("id:widget-support");
}, 120_000);

/** Few widgets, so that a test which changes them draws little. */
const few = (...outcomes: number[]): Widget[] =>
  [{ kind: "support", size: "small", outcome: null }, ...outcomes.map((outcome) => ({ kind: "decisions" as const, size: "medium" as const, outcome }))];

test("one outcome can have a widget of its own", async () => {
  const app = await openDashboard([full], storedLayout(few()));
  await app.press("id:edit-widgets");
  await app.waitFor("id:add-decisions-3");
  await app.press("id:add-decisions-3");
  await app.waitFor("id:widget-decisions-3 >> text:What is the one thing that would change your mind?");
  await app.press("id:add-decisions-1");
  await app.waitFor("id:widget-decisions-1");
  expect(kept(app)).toEqual(["support small", "decisions-3 medium", "decisions-1 medium"]);
}, 120_000);

/** Everything a grid holds is on the page, and this is all it says of the rest. */
const leftOut = (app: App, text: string) => app.waitFor(`id:left-out-widgets >> text:${text}`);

test("a change made from a widget's menu can be taken back where it was made, and later in edit mode", async () => {
  const app = await openDashboard();
  const start = kept(app);
  await choose(app, "tone", "Remove Widget");
  await app.waitFor("text:Removed: Tone");
  await app.press("role:button[Undo]");
  await app.waitFor("id:widget-tone");
  expect(kept(app)).toEqual(start);
  await app.waitFor("text:Removed: Tone", { state: "gone" });
  await choose(app, "agreement", "Medium");
  await app.waitFor("text:Agreement is now medium");
  await app.press("id:edit-widgets");
  await app.waitFor("id:edit-bar");
  // The bar has Undo now, so the notice with another one is gone.
  await app.waitFor("text:Agreement is now medium", { state: "gone" });
  expect(app.count("role:button[Undo]")).toBe(1);
  await app.press("role:button[Undo]");
  await app.waitUntil(() => kept(app).join() === start.join());
}, 120_000);

test("the message of a change goes with the widgets, and what was changed can still be taken back beside them", async () => {
  const app = await openDashboard();
  const start = kept(app);
  await choose(app, "tone", "Remove Widget");
  await app.waitFor("text:Removed: Tone");
  await app.press("role:tab[Simulation]");
  await app.waitFor("text:Removed: Tone", { state: "gone" });
  await app.press("role:tab[Overview]");
  await app.waitFor("id:widget-support");
  expect(app.count("text:Removed: Tone")).toBe(0);
  await app.keyboard.press("mod+z");
  await app.waitUntil(() => kept(app).join() === start.join());
}, 120_000);

test("what changes in edit mode is said with the place it leads to", async () => {
  const app = await openDashboard([full], storedLayout(few(0, 1)));
  await app.press("id:edit-widgets");
  await app.waitFor("text:Editing widgets");
  await choose(app, "support", "Move Later");
  await app.waitFor("text:Support, 2 of 3");
  await app.press("id:remove-support");
  await app.waitFor("text:Removed: Support");
  await app.press("role:button[Undo]");
  await app.waitFor("text:Undone: Removed: Support");
  await app.press("role:button[Redo]");
  await app.waitFor("text:Redone: Removed: Support");
  await app.press("id:add-support");
  await app.waitFor("text:Added: Support");
}, 120_000);

test("moving steps over the widgets that are left out", async () => {
  const layout = (["support", "decisions", "tone"] as const).map((kind) => ({ kind, size: kind === "decisions" ? ("large" as const) : ("small" as const), outcome: null }));
  const app = await openDashboard([{ name: "Statement only", outcomes: 0 }], storedLayout(layout));
  await choose(app, "support", "Move Later");
  await app.waitFor("text:Support, 2 of 2");
  expect(kept(app)).toEqual(["decisions-all large", "tone small", "support small"]);
}, 120_000);

test("a simulation without an outcome has no widget for it, and edit mode says so", async () => {
  const app = await openDashboard([{ name: "One outcome", outcomes: 1 }, { name: "No outcomes", outcomes: 0 }], storedLayout(few(2, 0)));
  await app.waitFor("id:widget-decisions-1");
  expect(app.shows("id:widget-decisions-3")).toBe(false);
  await app.press("id:edit-widgets");
  await app.waitFor("text:This simulation has no third outcome");
  await app.press("role:button[Done]");
  await app.press("role:treeitem[No outcomes]");
  await app.waitFor("id:widget-decisions-1", { state: "gone" });
  await app.waitFor("id:widget-support");
}, 120_000);

test("widgets that a simulation can never fill are left out, with one line that says so", async () => {
  const layout: Widget[] = [{ kind: "support", size: "small", outcome: null }, { kind: "decisions", size: "large", outcome: null }];
  const app = await openDashboard([{ name: "No outcomes", outcomes: 0 }], storedLayout(layout));
  await leftOut(app, "Not shown: Decisions (no outcomes)");
  expect(app.shows("id:widget-decisions-all")).toBe(false);
  await app.press("id:edit-widgets");
  await app.waitFor("id:widget-decisions-all >> text:This simulation has no outcomes");
  expect(app.shows("id:left-out-widgets")).toBe(false);
  expect(kept(app)).toEqual(["support small", "decisions-all large"]);

  const survey = await openDashboard([{ name: "Survey", rounds: 0, segments: 0, outcomes: 0 }]);
  await leftOut(survey, "Not shown: Minds changed, Leading voices, Notable posts and Activity (no discussion), Decisions (no outcomes), Segments (no segments)");
}, 120_000);

test("a damaged layout becomes the default one", async () => {
  for (const damaged of ['{"version":1,"widgets":[{"kind":"weather"}]}', '{"version":1,"widg']) {
    const app = await openDashboard([full], { "dashboard.layout": damaged });
    await app.waitFor("id:widget-report");
    expect(app.count("id:widget-support")).toBe(1);
  }
}, 120_000);

test("text that is cut tells all of it on hover, and text that fits does not", async () => {
  const layout: Widget[] = [{ kind: "decisions", size: "small", outcome: 2 }];
  const app = await openDashboardOf(layout);
  const question = "What is the one thing that would change your mind?";
  await app.hover(`id:open-decisions-3 >> text:${question}`);
  await app.waitUntil(() => app.count(`text:${question}`) === 2);
  await app.hover("text:/^Statement: /");
  await app.clock!.runFor(TOOLTIP_WAIT);
  expect(app.count("text:/^Statement: /")).toBe(1);
}, 120_000);

test("a cut question or statement above the widgets and a cut name in the gallery are told by key", async () => {
  const long = "The street should be closed to cars all week, with a place to unload before ten and a late bus on weekdays. ".repeat(6).trim();
  const app = await openResults({ runs: [{ ...full, setup: { question: `${long} Would you agree?`, statement: long } }], size: { width: 880, height: 900 } }, { fontScale: 1.3 });
  await openRun(app, full.name);
  await app.waitFor("id:widget-support");
  // The tooltip is over all else, and so the last text.
  const tabTo = async (text: string, most: number) => {
    for (let step = 0; step < most && app.texts().at(-1) !== text; step++) await app.keyboard.press("tab");
    expect(app.texts().at(-1)).toBe(text);
  };
  await tabTo(`${long} Would you agree?`, 20);
  await tabTo(`Statement: \u201c${long}\u201d`, 1);
  await app.press("id:edit-widgets");
  await app.waitFor("id:widget-gallery");
  await tabTo("Decisions: What is the one thing that would change your mind?", 80);
}, 120_000);

test("a line marks the toolbar's edge while the page is scrolled", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.waitFor("id:widget-report");
  expect(app.shows("id:scroll-edge")).toBe(false);
  await app.scroll("id:overview", 200);
  await app.waitFor("id:scroll-edge");
  await app.scroll("id:overview", -400);
  await app.waitFor("id:scroll-edge", { state: "gone" });
}, 120_000);

test("the widgets are arranged with the keyboard alone, and the focus always has a place", async () => {
  const layout = (["support", "sentiment", "tone", "changed"] as const).map((kind) => ({ kind, size: "small" as const, outcome: null }));
  const app = await openDashboardOf(layout);
  const press = (key: string) => app.keyboard.press(key);
  await app.press("id:edit-widgets");
  await app.waitFor("id:edit-bar");
  // The focus is on Done, so Return ends it, and then opens the first widget.
  await press("enter");
  await app.waitFor("id:edit-bar", { state: "gone" });
  await app.waitFor("id:edit-widgets");
  await app.clock!.runFor(50);
  await press("enter");
  await app.waitFor("id:widget-detail >> role:header[Support]");
  await press("escape");
  await app.waitFor("id:widget-detail", { state: "gone" });

  await app.press("id:edit-widgets");
  await app.waitFor("id:remove-sentiment");
  await app.press("id:remove-sentiment");
  await app.waitFor("id:widget-sentiment", { state: "gone" });
  await app.clock!.runFor(50);
  await press("enter");
  await app.waitFor("id:widget-tone", { state: "gone" });
  await app.clock!.runFor(50);
  await press("enter");
  await app.waitFor("id:widget-changed", { state: "gone" });
  await app.clock!.runFor(50);
  // The last in the row is gone, so it goes to the one before.
  await press("enter");
  await app.waitFor("id:widget-support", { state: "gone" });
  await app.clock!.runFor(50);
  // None is left, so it goes to the first that can be added, and from there to the next.
  await press("enter");
  await app.waitUntil(() => kept(app).join() === "support medium");
  await app.clock!.runFor(50);
  await press("enter");
  await app.waitUntil(() => kept(app).join() === "support medium,sentiment medium");
  await press("mod+z");
  await app.waitUntil(() => kept(app).join() === "support medium");
  await press("escape");
  await app.waitFor("id:edit-bar", { state: "gone" });
}, 120_000);

test("a widget that takes another size from its menu keeps the focus", async () => {
  const layout = (["support", "sentiment"] as const).map((kind) => ({ kind, size: "small" as const, outcome: null }));
  const app = await openDashboardOf(layout);
  await choose(app, "sentiment", "Medium");
  await app.waitUntil(() => kept(app)[1] === "sentiment medium");
  await app.clock!.runFor(50);
  await app.keyboard.press("enter");
  await app.waitFor("text:Move Earlier");
  await app.press("text:Move Earlier");
  await app.waitUntil(() => kept(app)[0] === "sentiment medium");
}, 120_000);

test("a widget is moved twice from its menu without the pointer", async () => {
  const layout = (["support", "sentiment", "tone"] as const).map((kind) => ({ kind, size: "small" as const, outcome: null }));
  const app = await openDashboardOf(layout);
  const press = async (key: string, times = 1) => {
    for (let time = 0; time < times; time++) {
      await app.keyboard.press(key);
      await app.clock!.runFor(50);
    }
  };
  await app.press("id:more-support");
  await app.waitFor("text:Move Later");
  // From above the first item, past the sizes. "Move Earlier" is off for the first widget.
  const sizes = sizesOf({ kind: "support", outcome: null }).length;
  await press("down", sizes + 1);
  await press("enter");
  await app.waitUntil(() => kept(app).join() === "sentiment small,support small,tone small");
  // The focus is still on its menu, wherever the widget went.
  await press("enter");
  await app.waitFor("text:Move Later");
  // From the first item, past the sizes and "Move Earlier".
  await press("down", sizes + 1);
  await press("enter");
  await app.waitUntil(() => kept(app).join() === "sentiment small,tone small,support small");
}, 120_000);

test("the last widget that can be added takes the focus", async () => {
  // All but Tone. A simulation without outcomes has Decisions only once.
  const layout = [...defaultFor(5).filter(({ kind }) => kind !== "tone")];
  const app = await openDashboard([{ name: "No outcomes", outcomes: 0 }], storedLayout(layout));
  await app.press("id:edit-widgets");
  await app.waitFor("id:add-tone");
  await app.press("id:add-tone");
  await app.waitFor("text:Every widget is on the dashboard.");
  await app.clock!.runFor(50);
  // The focus is on its button that removes it.
  await app.keyboard.press("enter");
  await app.waitFor("id:widget-tone", { state: "gone" });
  await app.waitFor("id:add-tone");
}, 60_000);
