/** What a person can read and do without knowing how it was made, with pictures of the places that say it. */
import { expect, test, type App } from "nsh/test";
import { readLayout, type Widget } from "../../src/pages/simulation/dashboard/layout";
import { textWidth } from "../../src/ui/cut";
import { popupsGone } from "../open-fake";
import type { FakeRun } from "./fake-results";
import { shootStill, still } from "../shoot";
import { openResults, openRun, pastTheirWidget, requestsOf, storedLayout, TOOLTIP_WAIT } from "./open-results";

const full: FakeRun = { name: "Close the street all week" };
const halfway: FakeRun = { name: "Halfway", status: "running", reached: 3 };
const tall = { width: 1180, height: 2400 };
const top = (app: App, selector: string): number => app.layout(selector)!.y;

const every: Widget[] = (["small", "medium", "large"] as const).map((size) => ({ kind: "trust", size, outcome: null }));

test("the checks count what was found, grade nothing, and say that nobody real was asked", async () => {
  for (const { size } of every) {
    const app = await openResults(
      { runs: [full, halfway] },
      { storage: storedLayout([{ kind: "trust", size, outcome: null }]) },
    );
    await openRun(app, full.name);
    await app.waitFor("id:open-trust >> text:Checks");
    await app.waitFor("id:open-trust >> text:/^1 warning$/");
    await app.waitFor("id:open-trust >> text:/changed when asked twice$/");
    await app.waitFor(`id:open-trust >> text:${size === "large" ? "Simulated people, not a forecast" : "Not a forecast"}`);
    await app.press("role:treeitem[Halfway]");
    await app.waitFor("id:open-trust >> text:28 of 28 answered something so far");
    await app.press("id:open-trust");
    await app.waitFor("id:widget-detail >> text:/The rest is checked when the run finishes\\.$/");
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-detail", { state: "gone" });
    expect(/\b(Good|Fair|Poor|Low)\b/.test(app.texts().join(" "))).toBe(false);
  }
}, 90_000);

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
      await app.waitFor("id:outputs >> text:/^first answers · / >> nth=0");
    }
    expect(app.shows("id:outputs >> text:/Appears when/")).toBe(false);
    await app.press("role:tab[Overview]");
    await app.press("role:treeitem[Harbour district]");
  }
}, 400_000);

test("a run that waits for its first call says once when it has numbers, and shows no empty widgets", async () => {
  const app = await openResults({ runs: [{ name: "Starting", status: "running", reached: -1, phase: "preparing" }], size: tall });
  await openRun(app, "Starting");
  await app.waitFor("text:Numbers appear after the first answers.");
  expect(app.shows("id:widget-grid")).toBe(false);
  await app.press("id:page-menu");
  await app.waitFor("text:Duplicate");
  expect(app.shows("text:Edit Widgets")).toBe(false);
  expect(app.shows("text:/0\\.0 s/")).toBe(false);
  expect(app.shows("text:When the run starts")).toBe(false);
}, 400_000);

test("Undo and Done are in view wherever edit mode is entered, and the toolbar's menu enters it too", async () => {
  const app = await openResults({ runs: [full] });
  await openRun(app, full.name);
  await app.waitFor("id:edit-widgets");
  await app.scroll("id:overview", 4000);
  await still(app);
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
}, 400_000);

test("agreement is told in ordinary words, with where they change", async () => {
  const app = await openResults({ runs: [full], size: tall });
  await openRun(app, full.name);
  await app.press("id:open-agreement");
  await app.waitFor("id:widget-detail >> text:/^At 1, everyone holds the same view\\. At 0, they are split/");
  await app.waitFor("id:widget-detail >> role:image[/on a scale from 0, far apart, to 1, one shared view$/]");
  expect(app.shows("id:widget-detail >> text:Where the word changes")).toBe(false);
  await app.press("id:widget-detail >> role:button[How this is measured]");
  for (const text of ["0.8 to 1.0", "0.6 to 0.8", "0.4 to 0.6", "0.0 to 0.4"]) await app.waitFor(`id:widget-detail >> text:${text}`);
  expect(app.count("id:widget-detail >> text:/, this simulation$/")).toBe(1);
}, 400_000);

const only = (kind: Widget["kind"], size: Widget["size"]) => ({ storage: storedLayout([{ kind, size, outcome: null }]) });

test("agreement has its line over the rounds on the medium widget and in the detail", async () => {
  const app = await openResults({ runs: [full] }, only("agreement", "medium"));
  await openRun(app, full.name);
  const line = "role:image[/^Agreement\\. First answers: 0\\.44, Round 1: 0\\.4\\d, .*Final poll: 0\\.50$/]";
  await app.waitFor(`id:open-agreement >> ${line}`);
  await app.waitFor("id:open-agreement >> text:0.44");
  await app.press("id:open-agreement");
  await app.waitFor("id:widget-detail >> text:Over the run");
  await app.waitFor(`id:widget-detail >> ${line}`);
}, 400_000);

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
    if (size === "medium") {
      expect(app.accessibility("id:open-sentiment")!.name!).toContain("on a scale from −1 to +1, +0.01 in the first answers");
      await app.waitFor("id:open-sentiment >> text:/^−1 to \\+1\\. First\\sanswers:\\s\\+0\\.01$/");
    }
    await app.press("id:open-sentiment");
    await app.waitFor("id:widget-detail >> text:People who feel");
    expect(app.shows("id:widget-detail >> text:Mean sentiment")).toBe(false);
    expect(app.count("id:widget-detail >> text:/^\\d+% · \\d+ of 28$/")).toBe(6);
  }
}, 400_000);

test("four segments fit on the medium widget, which says how many more there are", async () => {
  const app = await openResults({ runs: [{ ...full, people: 120, segments: 5 }] }, only("segments", "medium"));
  await openRun(app, full.name);
  await app.waitFor("id:open-segments >> text:People who support the statement, 1 more");
  expect(app.count("id:open-segments >> text:/^\\d+% · \\d+$/")).toBe(4);
}, 400_000);

test("a long segment name takes a second line in the large widget and is not cut", async () => {
  const app = await openResults({ runs: [{ ...full, people: 120, segments: 5 }] }, only("segments", "large"));
  await openRun(app, full.name);
  const [long, short] = ["Parents with young children", "Residents"].map((name) => `id:open-segments >> text:${name}`);
  await app.waitFor(long);
  expect(app.layout(long)!.height).toBe(2 * app.layout(short)!.height);
  // The last row still ends over the note, which says what a dash stands for.
  const note = app.layout("id:open-segments >> text:/^(Change|Since the) .*first answers/")!;
  expect(app.layout(long)!.y + app.layout(long)!.height < note.y).toBe(true);
}, 60_000);

test("the gap between segments is a headline only where chance alone would hardly give it", async () => {
  const few: FakeRun = { name: "Few", segments: 5, people: 18 };
  const apart: FakeRun = { name: "Apart", segments: 3, people: 27, apart: 0.9 };
  const many: FakeRun = { ...apart, name: "Many", people: 90 };
  const app = await openResults({ runs: [few, apart, many] }, only("segments", "small"));
  await openRun(app, few.name);
  await app.waitFor("id:open-segments >> text:5 segments");
  await app.waitFor("id:open-segments >> text:No clear difference");
  await app.waitFor("id:open-segments >> text:Gaps may be chance");
  await app.press("id:open-segments");
  await app.waitFor("id:widget-detail >> text:/The differences between segments may be chance\\.$/");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("role:treeitem[Apart]");
  await app.waitFor("id:open-segments >> text:/^[A-Z].* support it most$/");
  await app.waitFor("id:open-segments >> text:/^Least: \\d of 9$/");
  expect(app.count("text:/chance/")).toBe(0);
  // From ten people on, a segment has percentages, and the gap is in points.
  await app.press("role:treeitem[Many]");
  await app.waitFor("id:open-segments >> text:/^\\d+ points$/");
  await app.waitFor("id:open-segments >> text:Commuters over Residents");
  await app.press("id:open-segments");
  await app.waitFor("id:widget-detail >> text:Commuters");
  expect(app.count("id:widget-detail >> text:/differences between segments/")).toBe(0);
}, 60_000);

test("a notable post says what it has most of, and the posts are not read again for it", async () => {
  const app = await openResults({ runs: [full] }, only("posts", "large"));
  await openRun(app, full.name);
  await app.waitFor("id:open-posts >> text:/: most replies, \\d+$/");
  await app.waitFor("id:open-posts >> text:/: most (dis)?agreement, \\d+$/ >> nth=0");
  await app.press("id:open-posts");
  await app.waitFor("id:widget-detail >> text:Most replies");
  await app.waitFor("id:widget-detail >> text:/ · \\d+ repl(y|ies)(, \\d+ agreements?)?(, \\d+ disagreements?)?$/ >> nth=0");
  // Five posts, of which those that follow by their score have no label.
  expect(app.count("id:widget-detail >> text:Show person")).toBe(5);
  // Each button is told from the others by whom it shows.
  expect(app.count("id:widget-detail >> role:button[/^Show .+, (first answers|round \\d+)$/]")).toBe(5);
  expect(app.count("id:widget-detail >> text:/^Most /") <= 3).toBe(true);
  expect(requestsOf(app)["simulations/results"]! > 0).toBe(true);
  expect(requestsOf(app)["simulations/posts"]).toBe(undefined);
}, 400_000);

test("the share of a leading voice is the same on the widget and in its detail, under one name", async () => {
  const app = await openResults({ runs: [full], size: tall });
  await openRun(app, full.name);
  await app.waitFor("id:open-voices >> text:Leading voices");
  await app.waitFor("id:open-voices >> text:/^Weighted share /");
  await app.waitFor("id:open-voices >> text:/^\\d+% · \\d+$/ >> nth=0");
  const [, share] = app.accessibility("id:open-voices >> text:/^\\d+% · \\d+$/ >> nth=0")!.name!.match(/^(\d+%)/)!;
  await app.press("id:open-voices");
  await app.waitFor("id:widget-detail >> role:header[Leading voices]");
  await app.waitFor("id:widget-detail >> text:Share of responses, weighted. It measures attention, not persuasion.");
  await app.press("id:widget-detail >> role:button[How this is measured]");
  await app.waitFor("id:widget-detail >> text:/^A reply counts 2, an agreement 1 and a disagreement 0\.5\./");
  expect(app.accessibility("id:widget-detail >> text:/^\\d+%$/ >> nth=0")!.name).toBe(share);
  // The core names up to eight.
  expect(app.count("id:widget-detail >> role:button[/^Show .* in the simulation$/]")).toBe(8);
}, 400_000);

test("figures, meanings and notes line up along a row", async () => {
  const layout: Widget[] = (["support", "sentiment", "agreement", "changed", "trust"] as const).map((kind) => ({ kind, size: "small", outcome: null }));
  const app = await openResults({ runs: [full] }, { storage: storedLayout(layout) });
  await openRun(app, full.name);
  await app.waitFor("id:open-support");
  const meanings = ["text:/of 28$/", "text:/ed$|ive$/", "text:/agreement$|views$|^Divided$/", "text:/of people$/"];
  const levels = (["support", "sentiment", "agreement", "changed"] as const).map((kind, index) => top(app, `id:open-${kind} >> ${meanings[index]} >> nth=0`));
  expect(new Set(levels.map(Math.round)).size).toBe(1);
}, 400_000);

test("a report that nobody wrote takes no more room than a line, and says why it is not there", async () => {
  const app = await openResults({ runs: [{ name: "Statement only", outcomes: 0, analysis: false }, { name: "Broken off", status: "failed", reached: 2 }], size: tall });
  await openRun(app, "Statement only");
  await app.waitFor("id:left-out-widgets >> text:/^Not shown: Report \\(the model returned no usable report\\), .*Core themes \\(the model returned no usable themes\\)/");
  for (const kind of ["report", "themes", "decisions-all"]) expect(app.shows(`id:widget-${kind}`)).toBe(false);
  await app.press("role:treeitem[Broken off]");
  // Nobody stopped this one, so no place says so.
  await app.waitFor("id:left-out-widgets >> text:/^Not shown: Report and Core themes \\(failed after round 2 of 6\\)$/");
  expect(app.shows("text:/[Ss]topped/")).toBe(false);
}, 400_000);

test("first answers alone are one bar in one row, not a chart with nothing in it", async () => {
  const app = await openResults({ runs: [{ name: "Survey", rounds: 0 }], size: tall });
  await openRun(app, "Survey");
  await app.waitFor("id:open-opinion >> text:First answers. No discussion");
  expect(Math.abs(app.layout("id:widget-opinion")!.height - app.layout("id:widget-support")!.height) <= 1).toBe(true);
}, 400_000);

test("the report's headline is on the first screen, in a small window too", async () => {
  for (const size of [{ width: 880, height: 560 }, { width: 1176, height: 780 }]) {
    const app = await openResults({ runs: [full], size });
    await openRun(app, full.name);
    await app.waitFor("id:open-report >> text:Read report");
    const { y, height } = app.layout("id:widget-report")!;
    expect(y > 0 && y + height <= size.height).toBe(true);
    expect(top(app, "id:widget-support")).toBe(y);
  }
}, 400_000);

test("the report's headline is whole on two lines, and its summary has what a headline of one line leaves", async () => {
  const app = await openResults({ runs: [full] }, only("report", "medium"));
  await openRun(app, full.name);
  const headline = "id:open-report >> text:Support grows once people hear about deliveries";
  await app.waitFor(headline);
  const [card, title, summary] = [app.layout("id:open-report")!, app.layout(headline)!, app.layout("id:open-report >> text:/^Most people come/")!];
  const link = app.layout("id:open-report >> text:Read report")!;
  expect(title.width <= card.width).toBe(true);
  // Less than one more line is free over the link.
  expect(link.y - (summary.y + summary.height) < 20 + 7).toBe(true);
}, 60_000);

test("while a run goes on, widgets come with their data and one line names the rest", async () => {
  const app = await openResults({ runs: [{ name: "Halfway", status: "running", reached: 2 }], size: tall });
  await openRun(app, "Halfway");
  await app.waitFor("id:left-out-widgets >> text:No data yet: Core themes");
  await app.waitFor("id:widget-opinion");
  expect(app.shows("id:widget-themes")).toBe(false);
  // It leads the page once it is written, so its place is kept.
  await app.waitFor("id:open-report >> text:When the run finishes");
}, 400_000);

test("when a run finishes, what is on screen stays where it is", async () => {
  const run: FakeRun = { name: "Nearly done", status: "running", reached: 5, pace: 3 };
  const app = await openResults({ runs: [run], size: tall });
  await openRun(app, run.name);
  await app.waitFor("id:open-report >> text:When the run finishes");
  const kinds = ["report", "support", "sentiment", "opinion", "changed", "agreement", "decisions-all", "tone", "trust", "segments", "voices"];
  const places = () => kinds.map((kind) => {
    const { x, y, width, height } = app.layout(`id:widget-${kind}`)!;
    return `${kind} ${[x, y, width, height].map(Math.round).join(" ")}`;
  });
  const gridTop = () => app.layout("id:widget-grid")!.y;
  const [before, topBefore] = [places(), gridTop()];
  await app.waitUntil(() => app.shows("id:open-report >> text:Read report"), { timeout: 60_000 });
  // The bar of the run is gone, so all of it is higher by that.
  const higher = topBefore - gridTop();
  expect(places()).toEqual(before.map((place) => place.split(" ").map((part, at) => (at === 2 ? String(Number(part) - higher) : part)).join(" ")));
  // What came with the end stands after it.
  await app.waitFor("id:widget-themes");
}, 120_000);

test("an arrangement of one's own stays where it is too, and is kept as it was made", async () => {
  const run: FakeRun = { name: "Nearly done", status: "running", reached: 5, pace: 3 };
  const own = (["themes", "report", "support", "decisions", "tone"] as const).map((kind): Widget => ({ kind, size: kind === "decisions" ? "large" : "medium", outcome: null }));
  const app = await openResults({ runs: [run], size: tall }, { storage: storedLayout(own) });
  await openRun(app, run.name);
  await app.waitFor("id:left-out-widgets >> text:No data yet: Core themes");
  const left = (kind: string) => app.layout(`id:widget-${kind}`)!.x;
  const down = (kind: string) => top(app, `id:widget-${kind}`) - top(app, "id:widget-grid");
  const places = () => ["report", "support", "decisions-all", "tone"].map((kind) => `${kind} ${Math.round(left(kind))} ${Math.round(down(kind))}`);
  const before = places();
  await app.waitFor("id:widget-themes", { timeout: 60_000 });
  expect(places()).toEqual(before);
  // What is kept of a change is the change alone, and not where the themes are for now.
  await app.press("id:more-tone");
  await app.press("role:menuitemcheckbox[Small]");
  await app.waitFor("text:Tone is now small");
  expect(places().slice(0, 3)).toEqual(before.slice(0, 3));
  const kept = own.map((widget) => (widget.kind === "tone" ? { ...widget, size: "small" } : widget));
  expect(readLayout(JSON.parse(app.storage()["dashboard.layout"]))).toEqual(kept);
  // The next time the page opens, the themes are where they were put.
  await app.press("role:treeitem[Harbour district]");
  await openRun(app, run.name);
  await app.waitFor("id:widget-themes");
  await app.waitUntil(() => down("themes") === 0 && left("themes") < left("report"));
}, 120_000);

test("a question without a result says when there is one, and not in the words of an answer", async () => {
  const app = await openResults({ runs: [halfway] }, only("decisions", "large"));
  await openRun(app, halfway.name);
  await app.waitFor("id:open-decisions-all >> text:Results come when the run finishes");
  expect(app.count("id:open-decisions-all >> text:When the run finishes")).toBe(0);
}, 60_000);

test("the mean of a scale is whole at every width, and what it is compared with has a line of its own where they do not fit", async () => {
  for (const [width, fontScale] of [[880, 1], [1000, 1], [1180, 1], [1600, 1], [1180, 1.3]]) {
    const app = await openResults({ runs: [full], size: { width, height: 1000 } }, { ...only("decisions", "large"), fontScale });
    await openRun(app, full.name);
    const mean = "id:open-decisions-all >> text:/ on average$/";
    await app.waitFor(mean);
    const text = app.texts().find((one) => one.endsWith(" on average"))!;
    expect(app.layout(mean)!.width >= textWidth(text, 13 * fontScale) * 0.9).toBe(true);
    // A cut text has a tooltip, which would say it a second time.
    const change = "text:/since (the )?first answers$/";
    await app.hover(`id:open-decisions-all >> ${change}`);
    await app.clock!.runFor(TOOLTIP_WAIT);
    expect(app.count(change)).toBe(1);
    expect(pastTheirWidget(app, ["decisions-all"])).toEqual([]);
  }
}, 120_000);

test("a figure and its words stay together in a tall widget", async () => {
  const app = await openResults({ runs: [full] }, { ...only("support", "small"), fontScale: 1.3 });
  await openRun(app, full.name);
  const [figure, words] = ["text:/^\\d+%$/", "text:/^\\d+ of 28$/"].map((text) => app.layout(`id:open-support >> ${text}`)!);
  expect(words.y - (figure.y + figure.height) <= 44 * 1.3 + 1).toBe(true);
}, 60_000);

test("the example has only widgets with something in them", async () => {
  const app = await openResults({ runs: [{ name: "By hand", sample: true }], size: tall });
  await openRun(app, "By hand");
  await app.waitFor("id:left-out-widgets >> text:Not shown: Checks and Run details (example data)");
  for (const kind of ["trust", "run"]) expect(app.shows(`id:widget-${kind}`)).toBe(false);
}, 60_000);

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
}, 400_000);

test("news on the opinion chart explains its dot", async () => {
  const app = await openResults({ runs: [full], size: tall });
  await openRun(app, full.name);
  await app.waitFor("id:open-opinion >> text:News in round 3");
}, 400_000);

test("shares have their count and changes their unit", async () => {
  const app = await openResults({ runs: [full, { ...full, name: "At weekends", drift: 0.6 }], size: tall });
  await app.waitFor("text:/^[+−]\\d+ points?$/ >> nth=0");
  await openRun(app, full.name);
  await app.waitFor("id:open-themes >> text:/^\\d+% · \\d+$/ >> nth=0");
  await app.waitFor("id:open-voices >> text:/^\\d+% · \\d+$/ >> nth=0");
}, 400_000);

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
}, 400_000);

test("the toolbar says what a run is doing, whole, with a count of the people", async () => {
  for (const width of [1040, 1180]) {
    const app = await openResults({ runs: [{ name: "Asking", status: "running", reached: -1, phase: "baseline" }], size: { width, height: 780 } });
    await openRun(app, "Asking", "Simulation");
    const phase = app.layout("id:toolbar-phase");
    // A narrow toolbar shows only the marks of the rounds. At the size the app opens with there is room.
    if (width < 1180 && !phase?.width) continue;
    const words = app.layout("id:toolbar-phase >> text:First answers,")!;
    const count = app.layout("id:toolbar-phase >> text:9 of 28")!;
    expect(count.x + count.width <= phase!.x + phase!.width + 1).toBe(true);
    expect(words.width >= textWidth("First answers,", 12) * 0.85).toBe(true);
    await app.press("role:tab[Overview]");
    await app.waitFor("text:Collecting first answers, 9 of 28");
  }
}, 400_000);

test("a simulation has no views before its first run, and gets them with it", async () => {
  const app = await openResults({ runs: [full, { name: "Not yet", status: "draft" }] });
  await app.press("role:treeitem[Not yet]");
  await app.waitFor("role:button[Save draft]");
  expect(app.count("role:tab[Overview]")).toBe(0);
  expect(app.count("role:tab[Simulation]")).toBe(0);
  await app.press("role:treeitem[Close the street all week]");
  await app.waitFor("role:tab[Overview]");
  await app.waitFor("role:tab[Simulation]");
}, 400_000);

test("a long question takes a second line, and first answers are called that before anything else", async () => {
  const stopped: FakeRun = { name: "Stopped", status: "cancelled", reached: 4 };
  const app = await openResults({ runs: [stopped, full] }, only("decisions", "large"));
  await openRun(app, stopped.name);
  const question = "id:open-decisions-all >> text:First answers: What would you do on the first Saturday?";
  await app.waitFor(question);
  expect(app.layout(question)!.height >= 28).toBe(true);
  await app.press("role:tab[Simulation]");
  await app.waitFor("id:outputs >> text:/^first answers · \\d+ of 28 · /");
}, 400_000);

for (const [fontScale, name] of [[1, "All themes"], [1.3, "All"]] as const) {
  test(`the filter of the posts shows its first choice whole at a text size of ${fontScale}`, async () => {
    const app = await openResults({ runs: [full] }, { fontScale });
    await openRun(app, full.name, "Simulation");
    const choice = `id:theme-filter >> text:${name}`;
    await app.waitFor(choice);
    // Room for a font that is wider than the estimate.
    expect(app.layout(choice)!.width >= textWidth(name, 13 * fontScale) * 1.15).toBe(true);
  }, 60_000);
}

test("a change says what it is compared with, and in which unit", async () => {
  const large = await openResults({ runs: [full] }, only("decisions", "large"));
  await openRun(large, full.name);
  await large.waitFor("id:open-decisions-all >> text:/^[+−]\\d\\.\\d since (the )?first answers$/");
  // Beside someone who is missing there is one line, so the words are fewer and whole.
  const missing: FakeRun = { ...full, unclear: { views: 1 } };
  const support = await openResults({ runs: [missing] }, only("support", "small"));
  await openRun(support, missing.name);
  const short = "id:open-support >> text:No clear change";
  await support.waitFor(short);
  const words = support.texts().find((text) => /^No clear change$/.test(text))!;
  // The card's edges take 34 points.
  expect(textWidth(words, 12) * 1.04 <= support.layout("id:open-support")!.width - 34).toBe(true);
}, 400_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`pictures of what the numbers mean, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [full, halfway, { name: "Not yet", status: "draft" }] }, { colorScheme });
    await openRun(app, full.name);
    for (const id of ["agreement", "sentiment", "trust", "voices", "posts"]) {
      await app.press(`id:open-${id}`);
      await app.waitFor("id:widget-detail >> role:button[How this is measured]");
      await shootStill(app, `results-reading-${id}-${colorScheme}`);
      await app.press("id:widget-detail >> role:button[How this is measured]");
      await app.waitFor("id:widget-detail >> role:link[How the numbers are calculated]");
      await shootStill(app, `results-reading-${id}-measured-${colorScheme}`);
      await app.press("role:button[Done]");
      await app.waitFor("id:widget-detail", { state: "gone" });
    }
    await app.press("id:open-opinion");
    await app.waitFor("id:widget-detail >> text:How this is measured");
    await still(app);
    await app.hover("id:widget-detail >> id:opinion-chart");
    await shootStill(app, `results-reading-opinion-point-${colorScheme}`);
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-detail", { state: "gone" });
    await app.press("role:tab[Simulation]");
    await app.press("id:frame-3");
    await app.press("text:People");
    await app.press("role:button[/^Bram Berg, /]");
    await app.waitFor("id:person-details >> role:header[Bram Berg]");
    await shootStill(app, `results-reading-person-lines-${colorScheme}`);
    await app.press("id:show-setup");
    await app.waitFor("role:button[Back to results]");
    await shootStill(app, `results-reading-setup-${colorScheme}`);
    await app.press("role:treeitem[Not yet]");
    await app.waitFor("role:button[Save draft]");
    await shootStill(app, `results-reading-draft-${colorScheme}`);
  }, 400_000);
}

test("a run that stopped after its first answers calls them that, and says why there are no final ones", async () => {
  const early: FakeRun = { name: "Stopped at first", status: "cancelled", reached: 0 };
  const widgets: Widget[] = [
    { kind: "decisions", size: "medium", outcome: 0 },
    { kind: "decisions", size: "medium", outcome: 1 },
    { kind: "trust", size: "small", outcome: null },
  ];
  const app = await openResults({ runs: [early, full] }, { storage: storedLayout(widgets) });
  await openRun(app, early.name);
  await app.waitFor("id:open-decisions-1 >> text:First answers");
  await app.waitFor("id:open-decisions-2 >> text:Mean of the first answers");
  // Bars would stand for a final poll that nobody took.
  expect(app.count("id:open-decisions-2 >> role:image")).toBe(0);
  await app.press("id:open-decisions-2");
  await app.waitFor("id:widget-detail >> text:/^No final result: nobody answered this in the final poll\\. The mean of the first answers was \\d/");
  await app.waitFor("id:widget-detail >> text:28 of 28 gave a clear answer.");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("id:open-trust");
  await app.waitFor("id:widget-detail >> text:The run ended before the final poll asked how sure people are.");
  expect(app.count("id:widget-detail >> text:/NaN|null/")).toBe(0);
}, 60_000);

test("a change of views is set against people who were asked twice, in the engine's words", async () => {
  const app = await openResults({ runs: [full] }, only("changed", "small"));
  await openRun(app, full.name);
  await app.press("id:open-changed");
  await app.waitFor("id:widget-detail >> text:Asking the same question twice changed 3 of 28 views. The change after the discussion cannot be told apart from that.");
}, 60_000);

test("with many outcomes the widget shows fewer of them, and enough answers of each", async () => {
  const app = await openResults({ runs: [{ name: "Everything", outcomes: 8 }], size: tall });
  await openRun(app, "Everything");
  await app.waitFor("id:open-decisions-all >> text:/^and \\d more outcomes$/");
  // One question at most shows fewer than two of its answers, which the width of the font decides.
  const shown = ["Drive to another area", "Walk or cycle in", "A place to unload before ten"];
  expect(shown.filter((answer) => !app.shows(`id:open-decisions-all >> text:${answer}`))).toEqual([]);
}, 60_000);

test("who is left out of a figure is said in line with it, and has a mark only in a chart's legend", async () => {
  const app = await openResults({ runs: [{ name: "Some missing", people: 60, unclear: { views: 2 } }], size: tall });
  await openRun(app, "Some missing");
  await app.waitFor("id:open-support >> text:2 left out");
  const left = (selector: string) => app.layout(selector)!.x;
  expect(left("id:open-support >> text:2 left out")).toBe(left("id:open-support >> text:/^\\d+%$/"));
  expect(left("id:open-opinion >> text:2 unclear") > left("id:open-opinion >> text:News in round 3") - 1).toBe(true);
}, 60_000);

test("the row of a table tells by key what is cut in it", async () => {
  const refused: FakeRun = { name: "Refused", status: "failed", refused: true, reached: -1 };
  const app = await openResults({ runs: [refused], size: { width: 880, height: 700 } });
  await app.press("role:treeitem[Harbour district]");
  const row = "role:button[Open Refused]";
  await app.waitFor(row);
  const reason = "text:/^The endpoint rejected the API key/";
  expect(app.count(reason)).toBe(1);
  for (let step = 0; step < 12 && app.count(reason) === 1; step++) await app.keyboard.press("tab");
  expect(app.count(reason)).toBe(2);
  // One more step is on another control.
  await app.keyboard.press("tab");
  await app.waitUntil(() => app.count(reason) === 1);
}, 60_000);
