/** The Simulation tab: inputs and outputs, the graph, the lists beside it and the scrubber. With pictures: `nsh test --target linux`. */
import { textWidth } from "../../src/ui/cut";
import { positionNames } from "../../src/viz/format";
import { expect, test, type App } from "nsh/test";
import { shoot, shootStill } from "../shoot";
import type { FakeRun } from "./fake-results";
import { atPoint, openResults, openRun } from "./open-results";

const full: FakeRun = { name: "Close the street all week" };
const crowd: FakeRun = { name: "Crowd", people: 200, segments: 5 };
const small = { width: 1176, height: 776 };

async function openGraph(run: FakeRun, size = small): Promise<App> {
  const app = await openResults({ runs: [run], size });
  await openRun(app, run.name, "Simulation");
  await app.waitFor("id:agent-graph");
  return app;
}
/** What the graph says of who is selected. */
const said = (app: App): string => app.accessibility("id:agent-graph")?.value ?? "";
/** Whether `reached` comes about soon after a key. A key that went elsewhere changes nothing, which only its absence tells. */
const comes = (app: App, reached: () => boolean): Promise<boolean> =>
  app.waitUntil(reached, { timeout: 500 }).then(() => true, () => false);
/** Goes to the graph by key, backwards from the field beside it, and to a person in it. */
async function tabToGraph(app: App): Promise<void> {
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
const legend = (app: App, text: string): boolean => app.shows(`id:graph-legend >> text:${text}`);

test("the legend names the shapes and lines that are on screen, and no others", async () => {
  const app = await openGraph(full);
  await atPoint(app, "Final poll");
  await app.waitFor("id:graph-legend >> text:Follows");
  for (const other of ["Replies to", positionNames.unclear, "No view yet", "Select a person to see who they follow"]) expect(legend(app, other)).toBe(false);
  await app.press("id:frame-3");
  await atPoint(app, "Round 3");
  for (const kind of ["Replies to", "Agrees with", "Select a person to see who they follow"]) await app.waitFor(`id:graph-legend >> text:${kind}`);
  expect(legend(app, "Follows")).toBe(false);
  await app.press("text:People");
  await app.press("role:button[/^Bram Berg, /]");
  await app.waitFor("id:graph-legend >> text:Follows");
}, 120_000);

test("a run that is over but not saved has no progress over its graph, and all its points", async () => {
  const run: FakeRun = { name: "Disk full", status: "running", rounds: 2, reached: 2, pace: 1, unsaved: true };
  const app = await openGraph(run);
  await app.waitFor("role:progressbar[/^Round /] >> nth=0");
  await app.waitFor("id:toolbar-phase >> text:Not saved yet");
  await app.waitFor("role:image[/^This run is not saved yet because /] >> nth=1");
  expect(app.count("role:progressbar")).toBe(0);
  expect(app.count("role:button[Stop]")).toBe(0);
  // Its last answers came with the end.
  await app.press("id:frame-3");
  await atPoint(app, "Final poll");
  await app.press("id:frame-0");
  await atPoint(app, "First answers");
}, 120_000);

test("in a crowd the legend names follow lines only when a person's are shown", async () => {
  const app = await openGraph(crowd);
  await app.waitFor("id:graph-legend >> text:Select a person to see who they follow");
  expect(legend(app, "Follows")).toBe(false);
  await app.press("text:People");
  await app.press("role:button[/^Bram Berg, /]");
  await app.waitFor("id:graph-legend >> text:Follows");
}, 120_000);

test("the legend lies over the graph and not on it, and the graph keeps its place from round to round", async () => {
  const app = await openGraph(full);
  const places = [];
  for (const [frame, name] of [[0, "First answers"], [3, "Round 3"], [7, "Final poll"], [3, "Round 3"]] as const) {
    await app.press(`id:frame-${frame}`);
    await atPoint(app, name);
    const [names, graph] = [app.layout("id:graph-legend")!, app.layout("id:agent-graph")!];
    expect(names.y + names.height <= graph.y).toBe(true);
    places.push(graph.y);
  }
  // It grows once for the longest legend, and stays then.
  expect(places.at(-1)).toBe(places.at(-2));
}, 120_000);

test("the inputs are whole at the default window, with the values of the factors, and leave the graph half the height", async () => {
  const app = await openGraph(full);
  for (const label of ["Question", "Statement", "Background", "Factors", "People", "Events", "Model"]) {
    await app.waitFor(`id:inputs-outputs >> text:${label}`);
  }
  await app.waitFor("id:inputs-outputs >> text:Harbour Street should be closed to cars.");
  await app.waitFor("id:inputs-outputs >> text:/^Closure: Every day from 10 to 22 · Buses: /");
  await app.waitFor("id:inputs-outputs >> text:/^Round 3: The council publishes/");
  const [content, graph] = [app.layout("role:tabpanel")!, app.layout("id:agent-graph")!];
  expect(content.y + content.height - graph.y >= content.height / 2).toBe(true);
  await app.press("id:show-setup");
  await app.waitFor("id:back-to-results");
}, 120_000);

test("a result that must not be used says so over the outputs, also while they are collapsed", async () => {
  const app = await openGraph({ name: "Few replies", people: 24, unclear: { views: 9, noReply: 9 } });
  await app.waitFor("id:inputs-outputs >> text:/^Only \\d+ of 24 people .* Do not use this result\\.$/");
  // Said once, not under each of the four, so that the graph keeps its half.
  expect(app.count("id:outputs >> text:/left out/")).toBe(0);
  const [content, graph] = [app.layout("role:tabpanel")!, app.layout("id:agent-graph")!];
  expect(content.y + content.height - graph.y >= content.height / 2).toBe(true);
  await app.press("id:toggle-inputs");
  await app.waitFor("id:inputs-outputs", { state: "gone" });
  await app.waitFor("text:/^Only \\d+ of 24 people .* Do not use this result\\.$/");
}, 120_000);

test("the arrow keys go from person to person, say who it is, and Escape lets go", async () => {
  const app = await openGraph(full);
  await tabToGraph(app);
  const first = said(app);
  expect(/^[A-Z]\w+ [A-Z]\w+, .+, (Support|Neutral|Oppose)$/.test(first)).toBe(true);
  // Whoever is first is not at both edges.
  await app.keyboard.press("right");
  await app.keyboard.press("left");
  await app.keyboard.press("down");
  await app.waitUntil(() => said(app) !== first);
  // The focus is still in the graph, which hears Escape.
  await app.keyboard.press("escape");
  await app.waitFor("id:person-details", { state: "gone" });
  expect(said(app)).toContain("Nobody selected");
}, 120_000);

test("a person opened from the list takes the focus and gives it back to their row", async () => {
  const app = await openGraph(full);
  await app.press("text:People");
  const row = "role:button[/^Bram Berg, /]";
  await app.press(row);
  await app.waitFor("id:person-details >> text:View over time");
  await app.keyboard.press("escape");
  await app.waitFor("id:person-details", { state: "gone" });
  await app.waitFor(row);
  // Return on the row opens the same person again.
  await app.keyboard.press("enter");
  await app.waitFor("id:person-details >> role:header[Bram Berg]");
}, 120_000);

test("people are found by name or segment, and a person's lines are told by name", async () => {
  const app = await openGraph(full);
  await app.press("id:frame-3");
  await atPoint(app, "Round 3");
  await app.press("text:People");
  await app.type("id:find-person", "bram");
  await app.waitFor("role:button[/^Ada /]", { state: "gone" });
  await app.press("role:button[/^Bram Berg, /]");
  await app.waitFor("id:person-details >> text:/^Follows \\w+ \\w+(, \\w+ \\w+)* and \\w+ \\w+$/");
  await app.waitFor("id:person-details >> text:/^Followed by /");
  await app.press("role:button[Close]");
  await app.type("id:find-person", " nobody");
  await app.waitFor("text:Nobody found. Try a name, an occupation or a segment.");
}, 120_000);

test("the search says how many people it found", async () => {
  const app = await openGraph(full);
  await app.press("text:People");
  const news = (text: string) => app.waitFor(`role:status[${text}]`);
  await app.type("id:find-person", "bram");
  await news("2 people found");
  await app.type("id:find-person", " nobody");
  await news("Nobody found");
  await app.clear("id:find-person");
  await app.waitFor("role:status[/found$/]", { state: "gone" });
}, 120_000);

test("the button that collapses the inputs keeps the focus", async () => {
  const app = await openGraph(full);
  // Closed first, as "Show all" would be a stop on the way.
  await app.press("id:toggle-inputs");
  await app.waitFor("id:inputs-outputs", { state: "gone" });
  await tabToGraph(app);
  await app.keyboard.press("escape");
  await app.waitFor("id:person-details", { state: "gone" });
  // Texts that are cut may be stops on the way, on which Enter does nothing.
  for (let step = 0; step < 5; step++) {
    await app.keyboard.press("shift+tab");
    await app.keyboard.press("enter");
    if (await comes(app, () => app.count("id:inputs-outputs") > 0)) break;
  }
  await app.waitFor("id:inputs-outputs");
  await app.keyboard.press("enter");
  await app.waitFor("id:inputs-outputs", { state: "gone" });
  await app.keyboard.press("enter");
  await app.waitFor("id:inputs-outputs");
}, 120_000);

test("whether the inputs are shown is kept for the next launch, and the height decides until then", async () => {
  const key = "simulation.inputs.open";
  const opened = async (kept?: string, height = 776): Promise<App> => {
    const app = await openResults({ runs: [full], size: { ...small, height } }, kept === undefined ? {} : { storage: { [key]: kept } });
    await openRun(app, full.name, "Simulation");
    await app.waitFor("id:agent-graph");
    return app;
  };
  const isOpen = (app: App): boolean => app.count("id:inputs-outputs") > 0;
  const app = await opened();
  expect(isOpen(app)).toBe(true);
  await app.press("id:toggle-inputs");
  await app.waitFor("id:inputs-outputs", { state: "gone" });
  await app.waitUntil(() => app.storage()[key] === "false");
  // What an earlier version kept is read, and what is damaged leaves it to the height.
  expect(isOpen(await opened("false"))).toBe(false);
  expect(isOpen(await opened("maybe"))).toBe(true);
  expect(isOpen(await opened("0"))).toBe(true);
  expect(isOpen(await opened(undefined, 600))).toBe(false);
  expect(isOpen(await opened("true", 600))).toBe(true);
}, 240_000);

test("the scrubber says that news came in a round, and which", async () => {
  const app = await openGraph(full);
  await app.press("id:frame-3");
  await atPoint(app, "Round 3");
  expect(app.accessibility("id:scrubber")?.value).toContain("Round 3, news: The council publishes traffic counts");
  await app.waitFor("text:News: The council publishes traffic counts from a trial week.");
  // It can be read before that among the inputs, as what the person wrote.
  await app.waitFor("id:inputs-outputs >> text:Round 3: The council publishes traffic counts from a trial week.");
  await app.press("id:frame-2");
  await atPoint(app, "Round 2");
  expect(app.accessibility("id:scrubber")?.value).not.toContain("news");
}, 120_000);

test("the name of a point stays on one line", async () => {
  const app = await openGraph(full);
  await app.press("id:frame-0");
  await atPoint(app, "First answers");
  const name = app.layout("id:frame-name")!;
  expect(name.height < 13 * 1.5).toBe(true);
  // The widest system font takes a sixth more than the estimate.
  expect(name.width > textWidth("First answers", 13) * 1.15).toBe(true);
}, 120_000);

test("with larger text everything keeps its room", async () => {
  const app = await openResults({ runs: [full] }, { fontScale: 1.3 });
  await shootStill(app, "graph-space-large-text");
  await openRun(app, full.name, "Simulation");
  await app.press("id:frame-3");
  await atPoint(app, "Round 3");
  await shootStill(app, "graph-large-text");
  const [graph, scrubber, name] = ["id:agent-graph", "id:scrubber", "id:frame-name"].map((id) => app.layout(id)!);
  // The legend wraps first, and the graph makes room for it after.
  await app.waitUntil(() => {
    const keys = app.layout("id:graph-legend")!;
    return keys.y + keys.height <= app.layout("id:agent-graph")!.y;
  });
  expect(graph.height > 150).toBe(true);
  expect(scrubber.x + scrubber.width <= name.x).toBe(true);
  // On one line of 13 points, a third larger.
  expect(name.height < 13 * 1.3 * 1.5).toBe(true);
}, 120_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`a picture of a run that is over but not saved, ${colorScheme}`, async () => {
    const run: FakeRun = { name: "Disk full", status: "running", phase: "report", reached: 7, unsaved: true };
    const app = await openResults({ runs: [run] }, { colorScheme });
    await openRun(app, run.name, "Simulation");
    await app.waitFor("id:toolbar-phase >> text:Not saved yet");
    await shootStill(app, `graph-unsaved-${colorScheme}`);
  }, 400_000);

  test(`pictures of the graph through a run, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [full] }, { colorScheme });
    await openRun(app, full.name, "Simulation");
    await app.waitFor("id:scrubber");
    await shootStill(app, `graph-final-${colorScheme}`);
    await app.press("id:frame-0");
    await atPoint(app, "First answers");
    await shootStill(app, `graph-first-answers-${colorScheme}`);
    await app.press("id:frame-3");
    await atPoint(app, "Round 3");
    await shootStill(app, `graph-round-3-${colorScheme}`);
    await app.press("id:toggle-inputs");
    await shootStill(app, `graph-collapsed-${colorScheme}`);
    await app.press("text:People");
    await shootStill(app, `graph-people-${colorScheme}`);
    await app.press("role:button[/^Bram Berg, /]");
    await app.waitFor("id:person-details >> role:header[Bram Berg]");
    await shootStill(app, `graph-person-${colorScheme}`);
    await app.press("role:button[Close]");
    await app.press("role:tab[Overview]");
    await app.press("id:open-themes");
    await app.press("role:button[/^Show \\d+ posts on /] >> nth=0");
    await app.waitFor("id:posts-caption");
    await shootStill(app, `graph-theme-${colorScheme}`);
    await app.press("id:export-menu");
    await app.waitFor("role:menuitem[Report as Markdown…]");
    await shoot(app, `graph-export-menu-${colorScheme}`);
  }, 400_000);

  test(`pictures of the graph before there is anything, during a run, and with many people, ${colorScheme}`, async () => {
    const runs: FakeRun[] = [
      { name: "Starting", status: "running", reached: -1, phase: "preparing" },
      { name: "Asking", status: "running", reached: -1, phase: "baseline" },
      { name: "Halfway", status: "running", reached: 3 },
      crowd,
      { name: "Everything at once", outcomes: 8, segments: 12, people: 120, rounds: 10 },
      { name: "Few replies", people: 24, unclear: { views: 9, noReply: 9 } },
    ];
    const app = await openResults({ runs }, { colorScheme });
    await openRun(app, "Starting", "Simulation");
    await app.waitFor("text:The graph appears when the people are created.");
    await shoot(app, `graph-empty-${colorScheme}`);
    for (const { name } of runs.slice(1)) {
      await app.press("role:treeitem[Harbour district]");
      await openRun(app, name, "Simulation");
      await app.waitFor("id:agent-graph");
      await shootStill(app, `graph-${name.toLowerCase().replaceAll(" ", "-")}-${colorScheme}`);
    }
  }, 400_000);

  for (const size of [{ width: 880, height: 560 }, { width: 1600, height: 1000 }]) {
    test(`the graph in a window of ${size.width} by ${size.height}, ${colorScheme}`, async () => {
      const app = await openResults({ runs: [full], size }, { colorScheme });
      await openRun(app, full.name, "Simulation");
      await app.waitFor("id:scrubber");
      await shootStill(app, `graph-${size.width}-${colorScheme}`);
    }, 400_000);
  }
}
