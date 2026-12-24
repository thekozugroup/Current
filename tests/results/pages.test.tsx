/** What the pages of a simulation do, on the fake of `fake-results.ts`. */
import { expect, test, type App } from "nsh/test";
import type { RouteName } from "../../src/api/types";
import type { FakeRun } from "./fake-results";
import { atPoint, openResults, openRun, requestsOf } from "./open-results";
import { choose } from "../open-fake";
import { pressAndSee, still } from "../shoot";

const full: FakeRun = { name: "Close the street all week" };

/** How many requests for each route the app sends in `seconds`. */
async function requestsDuring(app: App, seconds: number): Promise<Partial<Record<RouteName, number>>> {
  const before = requestsOf(app);
  await app.clock!.runFor(seconds * 1000);
  const after = requestsOf(app);
  return Object.fromEntries(
    (Object.keys(after) as RouteName[]).map((route) => [route, after[route]! - (before[route] ?? 0)]).filter(([, count]) => count !== 0),
  );
}

test("the graph shows the newest point, and the scrubber goes to any other", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name, "Simulation");
  await app.waitFor("id:scrubber");
  await atPoint(app, "Final poll");
  await app.press("id:frame-3");
  await atPoint(app, "Round 3");
  await app.waitFor("text:News: The council publishes traffic counts from a trial week.");
  await app.waitFor("text:/posts?, round 3$/");
  await app.press("id:frame-0");
  await app.waitFor("text:28 posts, first answers");
}, 120_000);

test("playing goes through the run and stops at its end", async () => {
  const app = await openResults({ runs: [{ ...full, rounds: 2 }] });
  await openRun(app, full.name, "Simulation");
  await app.waitFor("id:scrubber");
  await app.press("role:button[Play the run]");
  await atPoint(app, "First answers");
  await app.waitFor("role:button[Pause]");
  await app.clock!.runFor(1_300);
  await atPoint(app, "Round 1");
  await app.clock!.runFor(4_000);
  await atPoint(app, "Final poll");
  expect(app.shows("role:button[Play the run]")).toBe(true);
}, 120_000);

test("a person opens from the list, with their view and posts, and closes again", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name, "Simulation");
  await app.press("text:People");
  await app.press("role:button[/^Bram Berg, /]");
  await app.waitFor("id:person-details >> role:header[Bram Berg]");
  await app.waitFor("id:person-details >> text:View over time");
  await app.press("role:button[Close]");
  await app.waitFor("id:person-details", { state: "gone" });
}, 120_000);

test("a name in the Overview opens that person in the graph", async () => {
  const app = await openResults({ runs: [full], size: { width: 1180, height: 3600 } });
  await openRun(app, full.name);
  await app.press("id:open-voices");
  await app.press("role:button[Show Nadia Aalto in the simulation]");
  await app.waitFor("id:person-details >> role:header[Nadia Aalto]");
  // The person has the focus, so Escape goes on to the graph, where the arrows go from person to person.
  await app.keyboard.press("escape");
  await app.waitFor("id:person-details", { state: "gone" });
  expect(app.accessibility("id:agent-graph")?.value).toBe("Nobody selected");
  await app.keyboard.press("down");
  await app.waitFor("id:person-details");
}, 120_000);

/** How many posts the list beside the graph says it has. */
const postsShown = (app: App): number => Number.parseInt(app.accessibility("id:posts-caption")?.name ?? "", 10);

test("the posts of a theme open from the Overview and can be left", async () => {
  const app = await openResults({ runs: [full], size: { width: 1180, height: 3600 } });
  await openRun(app, full.name);
  await app.press("id:open-themes");
  await app.press("role:button[/^Show \\d+ posts on /] >> nth=0");
  await app.waitFor("text:/^\\d+ posts, all rounds$/");
  const ofTheme = postsShown(app);
  // The theme they are about has the focus, so Return opens the list of themes.
  await app.keyboard.press("enter");
  await choose(app, "role:option[All themes]");
  // All the posts of the run again, which are more than any theme has.
  await app.waitUntil(() => postsShown(app) > ofTheme);
}, 120_000);

test("the inputs collapse to one line each, and stay so in the next simulation", async () => {
  const app = await openResults({ runs: [full, { name: "At weekends" }] });
  await openRun(app, full.name, "Simulation");
  await app.waitFor("text:Background");
  expect(app.shows("role:header[Inputs]") && app.shows("role:header[Outputs]")).toBe(true);
  await app.press("id:toggle-inputs");
  await app.waitFor("text:Background", { state: "gone" });
  expect(app.shows("role:header[Inputs]") && app.shows("role:header[Outputs]")).toBe(true);
  await app.press("role:treeitem[At weekends]");
  await app.press("role:tab[Simulation]");
  await app.waitFor("id:scrubber");
  expect(app.shows("text:Background")).toBe(false);
}, 120_000);

test("the point that the arrow keys choose in the opinion chart is said, and the one under the pointer is not", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.press("id:open-opinion");
  await app.waitFor("id:widget-detail >> id:opinion-chart");
  const said = "id:widget-detail >> text:/^First answers: .*support/";
  await app.hover("id:widget-detail >> id:opinion-chart");
  expect(app.shows(said)).toBe(false);
  // From the sheet's Done the chart is the next stop.
  for (let step = 0; step < 6 && !app.shows(said); step++) {
    await app.keyboard.press("tab");
    await app.keyboard.press("right");
  }
  await app.waitFor(said);
}, 60_000);

test("the opinion chart can be read as a table", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.press("id:open-opinion");
  await app.press("text:Show as table");
  await app.waitFor("text:Show as chart");
  expect(app.shows("id:widget-detail >> id:opinion-chart")).toBe(false);
  expect(app.shows("text:Round 6")).toBe(true);
}, 120_000);

test("an export saves the file the core wrote", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.press("id:export-menu");
  await choose(app, "role:menuitem[Data as JSON…]");
  await app.waitUntil(() => "test.saved" in app.storage());
  const saved = JSON.parse(app.storage()["test.saved"]) as { fileName: string; text: string };
  expect(saved.fileName).toBe("close-the-street-all-week.json");
  // What is in the file is what the core wrote, whole.
  expect(saved.text).toBe("# Close the street all week\n");
}, 120_000);

test("a run on screen goes on by itself until it is finished", async () => {
  const app = await openResults({ runs: [{ name: "Moving", status: "running", reached: -1, phase: "baseline", pace: 1, rounds: 2 }] });
  await openRun(app, "Moving");
  await app.waitFor("text:Numbers appear after the first answers.");
  await app.waitFor("text:The numbers are partial until the run finishes.", { timeout: 20_000 });
  await app.waitFor("text:Read report", { timeout: 60_000 });
  expect(app.shows("role:button[Stop…]")).toBe(false);
  expect(app.shows("id:export-menu")).toBe(true);
}, 120_000);

test("a run is followed with about one request a second, and left alone when it ends or the page is left", async () => {
  const app = await openResults(
    { runs: [{ name: "Standing", status: "running", reached: 3 }, { name: "Finished" }, { name: "Finished too" }] },
  );
  // The comparison under the table does not ask again while the lists are read for the run.
  expect((await requestsDuring(app, 10))["simulations/compare"]).toBe(undefined);
  await openRun(app, "Standing", "Simulation");
  await app.press("text:People");
  await app.press("role:button[/^Bram Berg, /]");
  await app.waitFor("id:person-details >> role:header[Bram Berg]");
  const during = await requestsDuring(app, 20);
  expect(Object.keys(during).sort()).toEqual(["simulations/list", "simulations/progress", "spaces/list"]);
  expect(during["simulations/progress"]! >= 18 && during["simulations/progress"]! <= 20).toBe(true);
  const total = Object.values(during).reduce((sum, count) => sum + count, 0);
  expect(total / 20 <= 2.1).toBe(true);
  await app.press("role:treeitem[Harbour district]");
  await app.clock!.runFor(1_500);
  expect((await requestsDuring(app, 10))["simulations/progress"]).toBe(undefined);
  await openRun(app, "Finished", "Simulation");
  expect((await requestsDuring(app, 10))["simulations/progress"]).toBe(undefined);
}, 120_000);

test("a run can be stopped, and what it collected stays", async () => {
  const app = await openResults({ runs: [{ name: "Standing", status: "running", reached: 3 }] });
  await openRun(app, "Standing");
  await app.press("role:button[Stop…]");
  await app.press("id:stop-run-action");
  await app.waitFor("text:Stopped after round 3 of 6 >> nth=0");
  expect(app.shows("id:opinion-chart")).toBe(true);
}, 120_000);

test("a failed run says why, and running it again asks first", async () => {
  const app = await openResults({ runs: [{ name: "Broken off", status: "failed", reached: 2 }] });
  await openRun(app, "Broken off");
  await app.waitFor("text:/^The endpoint had a server error/");
  await app.press("role:button[Run again…]");
  await app.waitFor("text:Run “Broken off” again?");
  await app.press("role:button[Delete and run]");
  await app.waitFor("text:Preparing the scenario");
  await app.waitFor("role:button[Stop…]");
  expect(app.shows("id:opinion-chart")).toBe(false);
  await app.waitFor("text:Numbers appear after the first answers.");
}, 120_000);

test("the comparison says whether a difference is clear", async () => {
  const runs: FakeRun[] = [
    { name: "Week", people: 100, drift: -0.5 },
    { name: "Weekends", people: 100, drift: 0.8 },
    { name: "Buses", people: 24, drift: 0.7 },
  ];
  const app = await openResults({ runs });
  await app.waitFor("text:The difference may be chance");
  await app.press("id:compare-a");
  await choose(app, "role:option[Week]");
  await app.waitFor("role:option[Week]", { state: "gone" });
  await app.press("id:compare-b");
  await choose(app, "role:option[Weekends]");
  await app.waitFor("text:Larger than chance among these people would explain");
}, 120_000);

test("a space with one finished run has nothing to compare", async () => {
  const app = await openResults({ runs: [full, { name: "Stopped", status: "cancelled", reached: 2 }] });
  await app.waitFor("role:button[Open Stopped]");
  expect(app.shows("role:header[Compare]")).toBe(false);
}, 120_000);

test("a failed run keeps the endpoint's own words apart from the reason", async () => {
  const app = await openResults({ runs: [{ name: "Broken off", status: "failed", reached: 2 }] });
  await openRun(app, "Broken off");
  await app.waitFor("text:The endpoint had a server error (503). Try again in a moment.");
  await app.waitFor("text:/^The endpoint answered: “upstream connect error/");
  await app.press("id:open-run");
  await app.waitFor("id:widget-detail >> text:/^The endpoint answered: “upstream connect error/");
  await app.waitFor("id:widget-detail >> text:Why it failed");
}, 120_000);

test("a run nobody answered shows no made up numbers, in the widgets, their details and the table", async () => {
  const app = await openResults({ runs: [{ name: "Silent", silent: true }] });
  await app.waitFor("text:No clear answers");
  await openRun(app, "Silent");
  await app.waitFor("id:open-support >> text:/^Nobody gave a clear answer/");
  // What has nothing at all to show is named once, at the end.
  await app.waitFor("text:/^Not shown: .*Minds changed, Agreement and Segments \\(nobody gave a clear answer\\)$/");
  for (const widget of ["agreement", "changed", "segments"]) expect(app.count(`id:open-${widget}`)).toBe(0);
  for (const [widget, text] of [
    ["support", "/^Nobody gave a clear answer on whether/"],
    ["sentiment", "Nobody said how they feel."],
    ["themes", "No views to tell where it leans"],
    ["decisions-all", "Nobody gave a clear answer, so there is no final result."],
    ["trust", "Nobody said how sure they are."],
  ]) {
    await app.press(`id:open-${widget}`);
    await app.waitFor(`id:widget-detail >> text:${text} >> nth=0`);
    // Checks counts the replies, which did come: nothing failed.
    expect(app.shows(`id:widget-detail >> text:${widget === "trust" ? "/NaN|null/" : "/^0%|NaN|null/"}`)).toBe(false);
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-detail", { state: "gone" });
  }
  await app.press("id:open-trust");
  await app.waitFor("id:widget-detail >> text:Failed in the final poll");
}, 120_000);

test("a run that stopped during a round names that round in every place", async () => {
  const app = await openResults({ runs: [{ name: "Stopped", status: "cancelled", reached: 3, midRound: true }], size: { width: 1180, height: 2400 } });
  await openRun(app, "Stopped");
  await app.waitFor("text:Stopped in round 4 of 6 >> nth=0");
  await app.waitFor("id:open-support >> text:Stopped in round 4 of 6");
  expect(app.count("text:/[Aa]fter round 3/")).toBe(0);
});

test("steps without a usable reply are counted of the steps, not of the calls", async () => {
  const app = await openResults({ runs: [{ name: "One silent", people: 24, unclear: { views: 1, noReply: 1 } }], size: { width: 1180, height: 2400 } });
  await openRun(app, "One silent");
  await app.press("id:open-run");
  // 24 people in the first answers, the same asked again, six rounds and the final poll.
  await app.waitFor("id:widget-detail >> text:Failed steps");
  await app.waitFor("id:widget-detail >> text:3 of 216, 1%");
  await app.waitFor("id:widget-detail >> text:213");
});

test("a segment in which nobody answered has no most common answer, and no tie", async () => {
  const app = await openResults({ runs: [{ name: "One unread", people: 9, segments: 9, unclear: { outcome: 3 } }], size: { width: 1180, height: 2400 } });
  await openRun(app, "One unread");
  await app.press("id:open-segments");
  await app.waitFor("id:widget-detail >> text:None >> nth=0");
  expect(app.count("id:widget-detail >> text:None")).toBe(3);
  expect(app.count("id:widget-detail >> text:/^Tied/")).toBe(0);
});

test("the graph is read again after a round only while it is on screen", async () => {
  const app = await openResults({ runs: [{ name: "Moving", status: "running", reached: 1, pace: 2 }] });
  await openRun(app, "Moving", "Simulation");
  await atPoint(app, "Round 2");
  await app.press("role:tab[Overview]");
  await app.waitFor("text:After round 2 of 6 >> nth=0");
  const read = requestsOf(app)["simulations/graph"]!;
  await app.waitFor("text:After round 4 of 6 >> nth=0");
  expect(requestsOf(app)["simulations/graph"]).toBe(read);
  await app.press("role:tab[Simulation]");
  await app.waitUntil(() => /^(Round [4-6]|Final poll)$/.test(app.accessibility("id:frame-name")?.name ?? ""));
});

/** A draft with a changed question, which another window or an agent has run since. */
async function editedAndRun(elsewhere: "running" | "completed" | "cancelled"): Promise<App> {
  const app = await openResults({ runs: [{ name: "Shared draft", status: "draft", elsewhere }] });
  await app.press("role:treeitem[Shared draft]");
  await app.waitFor("id:setup-question");
  await app.type("id:setup-question", " And at night?");
  // The lists are read again every ten seconds.
  await app.clock!.runFor(10_000);
  await app.waitFor("id:ran-elsewhere");
  expect(app.value("id:setup-question")).toContain("And at night?");
  return app;
}

test("a run started somewhere else leaves unsaved changes in the form, which saves them as a copy", async () => {
  for (const elsewhere of ["running", "completed"] as const) {
    const app = await editedAndRun(elsewhere);
    await app.waitFor("id:ran-elsewhere >> text:/^This was run somewhere else/");
    await app.press("id:setup-footer >> role:button[Save as copy]");
    await app.waitFor("role:treeitem[Copy of Shared draft]");
    await app.waitFor("id:ran-elsewhere", { state: "gone" });
    await app.waitFor("id:setup-question");
    expect(app.value("id:setup-question")).toContain("And at night?");
    await app.press("role:treeitem[Shared draft]");
    await app.waitFor("id:widget-grid");
  }
}, 60_000);

test("from a form whose draft was run somewhere else, the results are one question away", async () => {
  const app = await editedAndRun("cancelled");
  await app.waitFor("text:This was run somewhere else. Your changes are not saved.");
  await app.press("role:button[Show results]");
  await app.waitFor("text:Save your changes?");
  await app.press("role:button[Cancel]");
  expect(app.value("id:setup-question")).toContain("And at night?");
  await app.press("role:button[Show results]");
  await app.press("role:button[Leave without saving]");
  await app.waitFor("id:widget-grid");
  expect(app.count("id:setup-question")).toBe(0);
}, 60_000);

test("the results take the focus from the form that was in their place on the same page", async () => {
  const app = await editedAndRun("completed");
  await app.press("role:button[Show results]");
  await app.press("role:button[Leave without saving]");
  await app.waitFor("id:widget-grid");
  await app.waitFor("text:Save your changes?", { state: "gone" });
  await still(app);
  // One stop back from the page is the menu in the title bar.
  await pressAndSee(app, "shift+tab");
  await app.keyboard.press("enter");
  await app.waitFor("text:Rename…");
}, 60_000);

test("the setup takes the focus from the button beside the inputs that shows all of it", async () => {
  const app = await openResults({ runs: [{ name: "Stopped", status: "cancelled", reached: 3 }] });
  await openRun(app, "Stopped", "Simulation");
  await app.press("id:show-setup");
  await app.waitFor("id:setup-question");
  await still(app);
  // The first field, the space.
  await pressAndSee(app, "tab");
  await app.keyboard.press("enter");
  await app.waitFor("role:option[Harbour district]");
}, 60_000);

test("a page that was asked for and not opened does not take the focus from the sidebar later", async () => {
  const app = await openResults({ runs: [{ name: "Draft", status: "draft" }, { name: "First" }, { name: "Second" }] });
  await app.press("role:treeitem[Draft]");
  await app.waitFor("id:setup-question");
  await app.type("id:setup-question", " And at night?");
  await app.press("role:button[Search]");
  await app.waitFor("id:search-field");
  await app.type("id:search-field", "Second");
  await app.keyboard.press("enter");
  await app.waitFor("text:Save your changes?");
  await app.press("role:button[Cancel]");
  await app.waitFor("text:Save your changes?", { state: "gone" });
  await app.press("role:treeitem[First]");
  await app.press("role:button[Leave without saving]");
  await app.waitFor("role:header[First]");
  await app.press("role:treeitem[Second]");
  await app.waitFor("role:header[Second]");
  await app.waitFor("id:widget-grid");
  await still(app);
  // From the page, these two keys open the menu in the title bar, as above.
  await pressAndSee(app, "shift+tab");
  await app.keyboard.press("enter");
  await still(app);
  expect(app.shows("text:Rename…")).toBe(false);
}, 60_000);

test("loading what was run somewhere else, in place of the own changes, shows its results", async () => {
  // Of a run that ended early, whose setup can still change. A finished one only takes a copy.
  const app = await editedAndRun("cancelled");
  await app.press("id:setup-footer >> role:button[Save draft]");
  await app.press("id:setup-conflict-alternative");
  await app.waitFor("id:widget-grid");
  expect(app.count("id:ran-elsewhere")).toBe(0);
}, 60_000);

test("a form without unsaved changes gives way to a run that was started somewhere else", async () => {
  const app = await openResults({ runs: [{ name: "Shared draft", status: "draft", elsewhere: "running" }] });
  await app.press("role:treeitem[Shared draft]");
  await app.waitFor("id:setup-question");
  await app.clock!.runFor(10_000);
  await app.waitFor("id:widget-grid");
  expect(app.count("id:ran-elsewhere")).toBe(0);
}, 60_000);
