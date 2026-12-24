/** What a person can do next on the page of a simulation: after a failure, while a run goes on, and back from where that led. */
import { expect, test } from "nsh/test";
import { timeLeft } from "../../src/pages/simulation/words/run";
import type { Simulation } from "../../src/api/types";
import { KEY_REFUSED } from "../fake-core";
import { popupsGone } from "../open-fake";
import type { FakeRun } from "./fake-results";
import { atPoint, openResults, openRun } from "./open-results";
import { pressAndSee, shootStill, still } from "../shoot";

const full: FakeRun = { name: "Close the street all week" };

for (const colorScheme of ["light", "dark"] as const) {
  test(`a run that its endpoint refused has the steps that solve it, and they lead back to it, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [{ name: "Refused", status: "failed", reached: 2, refused: true }], endpoints: 1 }, { colorScheme });
    await openRun(app, "Refused");
    // The words lead to the button under them, not to another place.
    await app.waitFor("text:/^The endpoint rejected the API key \\(\\d+\\)\\. Choose Edit endpoint… to check the key\\.$/");
    expect(app.count("text:/in Settings/")).toBe(0);
    await shootStill(app, `results-refused-${colorScheme}`);
    await app.press("role:button[Edit endpoint…]");
    await app.waitFor("id:endpoint-key");
    await app.press("role:button[Cancel]");
    await app.waitFor("id:endpoint-key", { state: "gone" });
    await app.press("role:button[Edit setup]");
    await app.waitFor("id:setup-question");
    await app.press("id:back-to-results");
    await app.waitFor("text:This run failed");
    await app.waitFor("role:button[Run again…]");
  }, 400_000);
}

test("a failure that the endpoint's settings cannot solve does not lead to them, nor does a run that was stopped", async () => {
  const app = await openResults({ runs: [{ name: "Broken off", status: "failed", reached: 2 }, { name: "Stopped", status: "cancelled", reached: 2 }], endpoints: 1 });
  await openRun(app, "Broken off");
  await app.waitFor("role:button[Edit setup]");
  expect(app.shows("role:button[Edit endpoint…]")).toBe(false);
  await app.press("role:treeitem[Stopped]");
  await app.waitFor("text:Stopped after round 2 of 6");
  expect(app.shows("role:button[Edit endpoint…]")).toBe(false);
  await app.press("role:button[Edit setup]");
  await app.waitFor("id:setup-question");
  await still(app);
  // The button is gone, so the setup has the focus, and the next stop is its first field, the space.
  await pressAndSee(app, "tab");
  await app.keyboard.press("enter");
  await app.waitFor("role:option[Harbour district]");
}, 60_000);

test("a run that waited too long for its endpoint leads to the button that raises the timeout", async () => {
  const app = await openResults({ runs: [{ name: "Too slow", status: "failed", reached: 2, tooSlow: true }], endpoints: 1 });
  await openRun(app, "Too slow");
  await app.waitFor("text:The endpoint did not reply within 120 seconds. Choose Edit endpoint… to raise the timeout, or pick a faster model.");
  await app.press("role:button[Edit endpoint…]");
  await app.waitFor("id:endpoint-key");
}, 60_000);

test("a failure that the endpoint's address can put right leads to it", async () => {
  const app = await openResults({ runs: [{ name: "Nothing there", status: "failed", reached: 2, unreachable: true }], endpoints: 1 });
  await openRun(app, "Nothing there");
  await app.waitFor("text:/^Current could not reach the endpoint\\./");
  await app.press("role:button[Edit endpoint…]");
  await app.waitFor("id:endpoint-key");
}, 60_000);

test("nobody is sent to an endpoint that is no longer there", async () => {
  const app = await openResults({ runs: [{ name: "Broken off", status: "failed", reached: 2 }, { name: "Refused", status: "failed", reached: 2, refused: true }] });
  await openRun(app, "Broken off");
  await app.waitFor("role:button[Edit setup]");
  expect(app.shows("role:button[Edit endpoint…]")).toBe(false);
  await app.press("role:treeitem[Refused]");
  await app.waitFor(`text:${KEY_REFUSED}`);
  expect(app.shows("role:button[Edit endpoint…]")).toBe(false);
}, 60_000);

test("the outcomes that the graph has no room for lead to the Overview, which has the focus then", async () => {
  const app = await openResults({ runs: [{ name: "Everything", outcomes: 8 }] });
  await openRun(app, "Everything", "Simulation");
  await app.press("role:button[Show 3 more outcomes on the Overview]");
  await app.waitFor("id:widget-grid");
  await still(app);
  // The stop before the page is the last one of its title bar, its menu.
  await pressAndSee(app, "shift+tab");
  await app.keyboard.press("enter");
  await app.waitFor("role:menuitem[Edit Widgets]");
}, 60_000);

test("a run says how long it has left once the first answers are in", async () => {
  const app = await openResults({ runs: [{ name: "Halfway", status: "running", reached: 3 }, { name: "Early", status: "running", reached: -1, phase: "baseline" }] });
  await openRun(app, "Halfway");
  await app.waitFor("id:time-left");
  expect(app.accessibility("id:time-left")!.name!.endsWith(" left")).toBe(true);
  await app.press("role:treeitem[Early]");
  await app.waitFor("text:Numbers appear after the first answers.");
  expect(app.shows("id:time-left")).toBe(false);
}, 60_000);

test("the time left is as exact as it can be known", () => {
  const minute = 60_000;
  /** A quarter of the calls took a quarter of `minutes`, and a quarter of the run is done. */
  const left = (minutes: number, planned: number | null = 400) =>
    timeLeft({ progress: { fraction: 0.25 }, usage: { calls: 100, durationMs: (minutes * minute) / 4 } } as Simulation, planned);
  expect([0.5, 4, 12, 20, 60, 100, 200].map((minutes) => left(minutes))).toEqual([
    "Less than a minute left", "About 3 min left", "About 9 min left", "About 15 min left", "About 45 min left", "About 1.5 h left", "About 2.5 h left",
  ]);
  expect(left(4, null)).toBe(null);
});

test("the end of a run is said once", async () => {
  const app = await openResults({ runs: [{ name: "Moving", status: "running", reached: 0, pace: 1, rounds: 1 }] });
  await openRun(app, "Moving");
  await app.waitFor("text:The numbers are partial until the run finishes.");
  expect(app.shows("text:The run is finished")).toBe(false);
  await app.waitFor("text:The run is finished", { timeout: 40_000 });
}, 60_000);

test("a simulation that could not be read says why, and is read again on request", async () => {
  const app = await openResults({ runs: [full], failing: { "simulations/get": ["The database is busy."] } });
  await openRun(app, full.name);
  await app.waitFor("text:This simulation could not be read");
  await app.waitFor("text:The database is busy.");
  expect(app.shows("id:widget-grid")).toBe(false);
  await app.press("role:button[Try again]");
  await app.waitFor("id:widget-support");
  expect(app.shows("text:This simulation could not be read")).toBe(false);
}, 60_000);

test("a simulation that takes a moment to read says that it is being read, and nothing else", async () => {
  const app = await openResults({ runs: [full], slow: { "simulations/get": 2_000 } });
  await openRun(app, full.name);
  const reading = "role:progressbar[Reading the simulation]";
  await app.waitFor(reading);
  expect(app.shows("id:widget-grid")).toBe(false);
  expect(app.shows("text:This simulation could not be read")).toBe(false);
  await app.waitFor("id:widget-support");
  expect(app.shows(reading)).toBe(false);
}, 60_000);

test("settings lead back to the page they were opened from", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.press("role:button[Settings]");
  await app.waitFor("role:header[Settings]");
  await app.press("id:close-settings");
  await app.waitFor("id:widget-support");
  await app.press("role:button[Settings]");
  await app.waitFor("id:close-settings");
  await app.keyboard.press("escape");
  await app.waitFor("id:widget-support");
}, 60_000);

test("a finished run is compared from its page's menu, when there is another to compare it with", async () => {
  const app = await openResults({ runs: [full, { name: "At weekends" }] });
  await openRun(app, full.name);
  await app.press("id:page-menu");
  await app.press("text:Compare…");
  await popupsGone(app);
  await app.waitFor("id:compare-a");
  expect(app.shows("id:widget-grid")).toBe(false);

  const alone = await openResults({ runs: [full] });
  await openRun(alone, full.name);
  await alone.press("id:page-menu");
  await alone.waitFor("text:Show Setup");
  expect(alone.shows("text:Compare…")).toBe(false);
}, 60_000);

test("the form of a simulation that was run somewhere else has no tabs and no export over it", async () => {
  const app = await openResults({ runs: [{ name: "Shared draft", status: "draft", elsewhere: "completed" }] });
  await app.press("role:treeitem[Shared draft]");
  await app.waitFor("id:setup-question");
  await app.type("id:setup-question", " And at night?");
  await app.clock!.runFor(10_000);
  await app.waitFor("id:ran-elsewhere >> text:This was run somewhere else. Your changes are not saved.");
  expect(app.shows("role:tab[Overview]")).toBe(false);
  expect(app.shows("id:export-menu")).toBe(false);
  await app.waitFor("id:page-menu");
  await app.press("role:button[Show results]");
  await app.press("role:button[Leave without saving]");
  await app.waitFor("role:tab[Overview]");
  await app.waitFor("id:export-menu");
}, 60_000);

test("running a simulation again says what that takes", async () => {
  const app = await openResults({ runs: [{ name: "Broken off", status: "failed", reached: 2 }], endpoints: 1 });
  await openRun(app, "Broken off");
  await app.press("role:button[Run again…]");
  await app.waitFor("text:/^About .* model calls/");
}, 60_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`stopping a run asks once, and Return keeps it running, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [{ name: "Halfway", status: "running", reached: 3 }] }, { colorScheme });
    await openRun(app, "Halfway");
    await app.press("role:button[Stop…]");
    await app.waitFor("role:button[Keep running]");
    await shootStill(app, `results-stop-${colorScheme}`);
    await app.keyboard.press("enter");
    await app.waitFor("role:button[Keep running]", { state: "gone" });
    await app.waitFor("id:time-left");
    await app.press("role:button[Stop…]");
    await app.press("id:stop-run-action");
    await app.waitFor("text:Stopped after round 3 of 6 >> nth=0");
    expect(app.shows("role:button[Stop…]")).toBe(false);
  }, 400_000);
}

test("the graph of a run asks only for the points that came since, and for all of them when it runs again", async () => {
  const app = await openResults({ runs: [{ name: "Moving", status: "running", reached: 1, pace: 2 }] });
  const had = () => JSON.parse(app.storage()["test.graphs"] ?? "[]") as number[];
  await openRun(app, "Moving", "Simulation");
  await atPoint(app, "Round 3");
  expect(had()).toEqual([0, 2, 3]);
  // The people and the earlier points are still those of the first answer.
  await app.waitFor("id:agent-graph");
  await app.press("id:frame-1");
  await atPoint(app, "Round 1");

  await app.press("role:button[Stop…]");
  await app.press("id:stop-run-action");
  await app.press("role:button[Run again…]");
  await app.press("role:button[Delete and run]");
  const before = had().length;
  await app.waitUntil(() => had().slice(before).includes(1));
  await app.waitFor("id:agent-graph");
  expect(app.count("id:frame-3")).toBe(0);
}, 120_000);
