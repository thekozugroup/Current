/** What a person can read and do without knowing how it was made, with pictures of the places that say it. */
import { expect, test, type App } from "nsh/test";
import { type Widget, writeLayout } from "../../src/pages/simulation/dashboard/layout";
import { popupsGone } from "../open-fake";
import { shoot } from "../shoot";
import type { FakeRun } from "./fake-results";
import { atPoint, openResults, openRun, requestsOf } from "./open-results";

const full: FakeRun = { name: "Close the street all week" };
const halfway: FakeRun = { name: "Halfway", status: "running", reached: 3 };
const tall = { width: 1180, height: 2400 };
const top = (app: App, selector: string): number => app.layout(selector)!.y;

const every: Widget[] = (["small", "medium", "large"] as const).map((size) => ({ kind: "trust", size, outcome: null }));

test("the checks count what was found, grade nothing, and say that nobody real was asked", async () => {
  for (const { size } of every) {
    const app = await openResults(
      { runs: [full, halfway, { name: "By hand", sample: true }] },
      { storage: { "dashboard.layout": writeLayout([{ kind: "trust", size, outcome: null }]) } },
    );
    await openRun(app, full.name);
    await app.waitFor("id:open-trust >> text:Checks");
    await app.waitFor("id:open-trust >> text:/^No warnings$/");
    await app.waitFor("id:open-trust >> text:/changed when asked twice$/");
    await app.waitFor(`id:open-trust >> text:${size === "small" ? "Not a forecast" : "Simulated people, not a forecast"}`);
    await app.press("role:treeitem[Halfway]");
    await app.waitFor("id:open-trust >> text:28 of 28 answered so far");
    await app.press("id:open-trust");
    await app.waitFor("id:widget-detail >> text:/The rest is checked when the run finishes\\.$/");
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-detail", { state: "gone" });
    await app.press("role:treeitem[By hand]");
    await app.waitFor("id:open-trust >> text:Example data. Nothing was checked.");
    expect(/\b(Good|Fair|Poor|Low)\b/.test(app.texts().join(" "))).toBe(false);
  }
}, 90_000);

test("the legend names the lines that are on screen, and no others", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name, "Simulation");
  await atPoint(app, "Final poll");
  await app.waitFor("id:graph-legend >> text:Follows");
  expect(app.shows("id:graph-legend >> text:Replies to")).toBe(false);
  await app.press("id:frame-3");
  await atPoint(app, "Round 3");
  await app.waitFor("id:graph-legend >> text:Replies to");
  await app.waitFor("id:graph-legend >> text:Agrees with");
  await app.waitFor("id:graph-legend >> text:Follows");
}, 120_000);

test("in a crowd the legend names follow lines only when a person's are shown", async () => {
  const app = await openResults({ runs: [{ name: "Crowd", people: 200, segments: 5 }] });
  await openRun(app, "Crowd", "Simulation");
  await app.waitFor("id:graph-legend >> text:Select a person to see who they follow");
  expect(app.shows("id:graph-legend >> text:Follows")).toBe(false);
  await app.press("text:People");
  await app.press("role:button[/^Bram Berg, /]");
  await app.waitFor("id:graph-legend >> text:Follows");
}, 120_000);

test("the inputs are whole at the default window, with the statement, and leave the graph half the height", async () => {
  const app = await openResults({ runs: [full], size: { width: 1176, height: 776 } });
  await openRun(app, full.name, "Simulation");
  await app.waitFor("id:agent-graph");
  for (const label of ["Question", "Statement", "Background", "Factors", "People", "Events", "Model"]) {
    await app.waitFor(`id:inputs-outputs >> text:${label}`);
  }
  await app.waitFor("id:inputs-outputs >> text:Harbour Street should be closed to cars.");
  await app.waitFor("id:inputs-outputs >> text:2: Closure, Buses");
  await app.waitFor("id:inputs-outputs >> text:1, in round 3");
  const content = app.layout("role:tabpanel")!;
  const graph = app.layout("id:agent-graph")!;
  expect(content.y + content.height - graph.y >= content.height / 2).toBe(true);
  await app.press("id:show-setup");
  await app.waitFor("id:back-to-results");
}, 120_000);

test("both tabs say the same about an outcome, during a run and after it", async () => {
  const app = await openResults({ runs: [halfway, full], size: tall });
  for (const { name } of [halfway, full]) {
    await openRun(app, name);
    await app.waitFor("id:open-support");
    const support = app.accessibility("id:open-support")!.name!;
    const figure = /\d+%/.exec(support)![0];
    await app.press("role:tab[Simulation]");
    await app.waitFor(`id:outputs >> text:${figure} >> nth=0`);
    if (name === halfway.name) {
      await app.waitFor("text:After round 3 of 6");
      await app.waitFor("id:outputs >> text:/ · first answers$/ >> nth=0");
    }
    expect(app.shows("id:outputs >> text:/Appears when/")).toBe(false);
    await app.press("role:tab[Overview]");
    await app.press("role:treeitem[Harbour district]");
  }
}, 120_000);

test("a run that waits for its first call says so, and shows no time that has not passed", async () => {
  const app = await openResults({ runs: [{ name: "Starting", status: "running", reached: -1, phase: "preparing" }], size: tall });
  await openRun(app, "Starting");
  await app.waitFor("text:No model calls counted yet >> nth=0");
  await app.waitFor("id:open-run >> text:No model calls counted yet");
  expect(app.shows("text:/0\\.0 s/")).toBe(false);
  expect(app.shows("text:When the run starts")).toBe(false);
}, 120_000);

test("Undo and Done are in view wherever edit mode is entered, and the toolbar's menu enters it too", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.waitFor("id:edit-widgets");
  await app.scroll("id:overview", 4000);
  await app.wait(200);
  await app.press("id:edit-widgets");
  await app.waitFor("id:widget-gallery");
  const { height } = { height: 780 };
  for (const button of ["Undo", "Done"]) {
    const y = top(app, `role:button[${button}]`);
    expect(y >= 0 && y < 120 && y < height).toBe(true);
  }
  expect(top(app, "id:widget-gallery") < height).toBe(true);
  await app.press("role:button[Done]");
  await app.waitFor("id:edit-bar", { state: "gone" });
  await app.press("id:page-menu");
  await app.press("text:Edit Widgets");
  await popupsGone(app);
  await app.waitFor("id:edit-bar");
  await app.keyboard.press("escape");
  await app.waitFor("id:edit-bar", { state: "gone" });
}, 120_000);

test("agreement is told in ordinary words, with where they change", async () => {
  const app = await openResults({ runs: [full], size: tall });
  await openRun(app, full.name);
  await app.press("id:open-agreement");
  await app.waitFor("id:widget-detail >> text:/^At 1, everyone holds the same view\\. At 0, half of the people/");
  await app.waitFor("id:widget-detail >> role:image[/on a scale from 0, far apart, to 1, one shared view$/]");
  for (const text of ["0.8 to 1.0", "0.6 to 0.8", "0.4 to 0.6", "0.0 to 0.4"]) await app.waitFor(`id:widget-detail >> text:${text}`);
  expect(app.count("id:widget-detail >> text:/, this simulation$/")).toBe(1);
}, 120_000);

const only = (kind: Widget["kind"], size: Widget["size"]) => ({ storage: { "dashboard.layout": writeLayout([{ kind, size, outcome: null }]) } });

test("agreement has its line over the rounds on the medium widget and in the detail", async () => {
  const app = await openResults({ runs: [full] }, only("agreement", "medium"));
  await openRun(app, full.name);
  const line = "role:image[/^Agreement\\. First answers: 0\\.27, Round 1: 0\\.29, .*Final poll: 0\\.41$/]";
  await app.waitFor(`id:open-agreement >> ${line}`);
  await app.waitFor("id:open-agreement >> text:0.27");
  await app.press("id:open-agreement");
  await app.waitFor("id:widget-detail >> text:Over the run");
  await app.waitFor(`id:widget-detail >> ${line}`);
}, 120_000);

test("sentiment tells how many people feel which way, and felt so at first", async () => {
  for (const size of ["medium", "large"] as const) {
    const app = await openResults({ runs: [full] }, only("sentiment", size));
    await openRun(app, full.name);
    await app.waitFor("id:open-sentiment >> role:image[/^Sentiment\\. First answers: .*Final poll: /]");
    for (const mood of ["Positive", "Neutral", "Negative"]) expect(app.shows(`id:open-sentiment >> text:${mood}`)).toBe(true);
    // Everyone is in one of the three.
    const counts = [0, 1, 2].map((nth) => app.accessibility(`id:open-sentiment >> text:/^\\d+% · \\d+$/ >> nth=${size === "large" ? nth * 2 + 1 : nth}`)!.name!);
    expect(counts.reduce((sum, text) => sum + Number(text.split(" · ")[1]), 0)).toBe(28);
    if (size === "large") await app.waitFor("id:open-sentiment >> text:First");
    await app.press("id:open-sentiment");
    await app.waitFor("id:widget-detail >> text:People who feel");
    expect(app.count("id:widget-detail >> text:/^\\d+% · \\d+ of 28$/")).toBe(6);
  }
}, 120_000);

test("four segments fit on the medium widget, which says how many more there are", async () => {
  const app = await openResults({ runs: [{ ...full, people: 120, segments: 5 }] }, only("segments", "medium"));
  await openRun(app, full.name);
  await app.waitFor("id:open-segments >> text:People who support the statement, 1 more");
  expect(app.count("id:open-segments >> text:/^\\d+% · \\d+$/")).toBe(4);
}, 120_000);

test("a notable post says what it has most of, and the posts are not read again for it", async () => {
  const app = await openResults({ runs: [full] }, only("posts", "large"));
  await openRun(app, full.name);
  await app.waitFor("id:open-posts >> text:/: most replies, \\d+$/");
  await app.waitFor("id:open-posts >> text:/: most (dis)?agreement, \\d+$/ >> nth=0");
  await app.press("id:open-posts");
  await app.waitFor("id:widget-detail >> text:Most replies");
  await app.waitFor("id:widget-detail >> text:/ · \\d+ repl(y|ies), \\d+ agreements?, \\d+ disagreements?$/ >> nth=0");
  // Five posts, of which those that follow by their score have no label.
  expect(app.count("id:widget-detail >> role:button[Show person]")).toBe(5);
  expect(app.count("id:widget-detail >> text:/^Most /") <= 3).toBe(true);
  expect(requestsOf(app)["simulations/results"]! > 0).toBe(true);
  expect(requestsOf(app)["simulations/posts"]).toBe(undefined);
}, 120_000);

test("the share of a leading voice is the same on the widget and in its detail, under one name", async () => {
  const app = await openResults({ runs: [full], size: tall });
  await openRun(app, full.name);
  await app.waitFor("id:open-voices >> text:Leading voices");
  await app.waitFor("id:open-voices >> text:/^Share of responses, weighted/");
  await app.waitFor("id:open-voices >> text:/^\\d+% · \\d+$/ >> nth=0");
  const [, share] = app.accessibility("id:open-voices >> text:/^\\d+% · \\d+$/ >> nth=0")!.name!.match(/^(\d+%)/)!;
  await app.press("id:open-voices");
  await app.waitFor("id:widget-detail >> role:header[Leading voices]");
  await app.waitFor("id:widget-detail >> text:/a reply counts 2, an agreement 1 and a disagreement a half/");
  expect(app.accessibility("id:widget-detail >> text:/^\\d+%$/ >> nth=0")!.name).toBe(share);
  // The core names up to eight.
  expect(app.count("id:widget-detail >> role:button[/^Show .* in the simulation$/]")).toBe(8);
}, 120_000);

test("figures, meanings and notes line up along a row", async () => {
  const layout: Widget[] = (["support", "sentiment", "agreement", "changed", "trust"] as const).map((kind) => ({ kind, size: "small", outcome: null }));
  const app = await openResults({ runs: [full] }, { storage: { "dashboard.layout": writeLayout(layout) } });
  await openRun(app, full.name);
  await app.waitFor("id:open-support");
  const meanings = ["text:/of 28$/", "text:/ed$|ive$/", "text:/agreement$|views$|^Divided$/", "text:/of people$/"];
  const levels = (["support", "sentiment", "agreement", "changed"] as const).map((kind, index) => top(app, `id:open-${kind} >> ${meanings[index]} >> nth=0`));
  expect(new Set(levels.map(Math.round)).size).toBe(1);
}, 120_000);

test("a widget with nothing to show is one small square, and the others close up around it", async () => {
  const app = await openResults({ runs: [{ name: "Statement only", outcomes: 0, analysis: false }, full], size: tall });
  await openRun(app, "Statement only");
  await app.waitFor("id:widget-decisions-all >> text:No outcomes were defined for this simulation");
  const unit = app.layout("id:widget-tone")!.height;
  for (const kind of ["decisions-all", "report"]) {
    const { width, height } = app.layout(`id:widget-${kind}`)!;
    expect(Math.abs(width - unit) <= 1 && Math.abs(height - unit) <= 1).toBe(true);
  }
}, 120_000);

test("the setup of a finished run leads back to the tab it was opened from", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name, "Simulation");
  await app.press("id:show-setup");
  await app.waitFor("role:button[Back to results]");
  expect(app.accessibility(`role:treeitem[${full.name}]`)?.selected).toBe(true);
  await app.press("id:back-to-results");
  await app.waitFor("id:scrubber");
  await app.press("role:tab[Overview]");
  await app.press("id:page-menu");
  await app.press("text:Show Setup");
  await popupsGone(app);
  await app.waitFor("id:back-to-results");
  await app.keyboard.press("escape");
  await app.waitFor("id:widget-grid");
}, 120_000);

test("news on the opinion chart explains its dot", async () => {
  const app = await openResults({ runs: [full], size: tall });
  await openRun(app, full.name);
  await app.waitFor("id:open-opinion >> text:News in round 3");
}, 120_000);

test("shares have their count and changes their unit", async () => {
  const app = await openResults({ runs: [full, { ...full, name: "At weekends", drift: 0.6 }], size: tall });
  await app.waitFor("text:/^[+\u2212]\\d+ points?$/ >> nth=0");
  await openRun(app, full.name);
  await app.waitFor("id:open-themes >> text:/^\\d+% \u00b7 \\d+$/ >> nth=0");
  await app.waitFor("id:open-voices >> text:/^\\d+% \u00b7 \\d+$/ >> nth=0");
}, 120_000);

test("a point of the scrubber is wide enough to hit, and many points stay in the bar", async () => {
  const app = await openResults({ runs: [full, { name: "Long", rounds: 30 }] });
  await openRun(app, full.name, "Simulation");
  await app.waitFor("id:scrubber");
  expect(app.layout("id:frame-1")!.width >= 20).toBe(true);
  await app.press("role:treeitem[Long]");
  await app.press("role:tab[Simulation]");
  await app.waitFor("id:frame-31");
  const bar = app.layout("id:scrubber")!;
  const name = app.layout("id:frame-name")!;
  expect(bar.x + bar.width <= name.x).toBe(true);
}, 120_000);

test("the count of a phase stays readable in the toolbar", async () => {
  const app = await openResults({ runs: [{ name: "Asking", status: "running", reached: -1, phase: "baseline" }] });
  await openRun(app, "Asking", "Simulation");
  await app.waitFor("id:toolbar-phase >> text:/^, \\d+ of \\d+$/");
  const phase = app.layout("id:toolbar-phase")!;
  const count = app.layout("id:toolbar-phase >> text:/^, \\d+ of \\d+$/")!;
  expect(count.x + count.width <= phase.x + phase.width + 1).toBe(true);
}, 120_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`pictures of what the numbers mean, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [full, halfway] }, { colorScheme });
    await openRun(app, full.name);
    for (const id of ["agreement", "sentiment", "trust", "voices", "posts"]) {
      await app.press(`id:open-${id}`);
      await app.waitFor("id:widget-detail >> text:How this is measured");
      await app.wait(300);
      await shoot(app, `results-reading-${id}-${colorScheme}`);
      await app.press("role:button[Done]");
      await app.waitFor("id:widget-detail", { state: "gone" });
    }
    await app.press("role:tab[Simulation]");
    await app.press("id:frame-3");
    await app.press("text:People");
    await app.press("role:button[/^Bram Berg, /]");
    await app.waitFor("id:person-details >> role:header[Bram Berg]");
    await app.wait(300);
    await shoot(app, `results-reading-person-lines-${colorScheme}`);
    await app.press("id:show-setup");
    await app.waitFor("role:button[Back to results]");
    await app.wait(300);
    await shoot(app, `results-reading-setup-${colorScheme}`);
  }, 120_000);
}
