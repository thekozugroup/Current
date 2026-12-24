/** People whose answers could not be read: what every place says about them, with pictures in light and dark. */
import { expect, test, type App } from "nsh/test";
import { type Widget, type WidgetSize } from "../../src/pages/simulation/dashboard/layout";
import { textWidth } from "../../src/ui";
import type { FakeRun } from "./fake-results";
import { shootStill } from "../shoot";
import { atPoint, openResults, openRun, pastTheirWidget, storedLayout, TOOLTIP_WAIT } from "./open-results";

/** Everyone who said something clear chose the first option. Eleven others are in no share: ten unclear, one without a reply. */
const split: FakeRun = { name: "Thirteen clear answers", people: 24, unclear: { views: 2, noReply: 1, outcome: 11 } };
const noViews: FakeRun = { name: "Nobody takes a side", people: 24, unclear: { views: 24 } };
/** Stopped before a poll asked the outcomes again, so their first answers are shown. */
const stopped: FakeRun = { ...split, name: "Stopped early", status: "cancelled", reached: 4 };
const everyone: FakeRun = { name: "Everyone clear", people: 24 };

const widget = (kind: Widget["kind"], size: WidgetSize, outcome: number | null = null): Widget => ({ kind, size, outcome });
const layouts: Record<WidgetSize, Widget[]> = {
  small: [widget("support", "small"), widget("decisions", "small", 0), widget("decisions", "small", 1), widget("trust", "small"), widget("changed", "small"), widget("agreement", "small")],
  medium: [widget("support", "medium"), widget("decisions", "medium", 0), widget("opinion", "medium"), widget("trust", "medium"), widget("voices", "medium"), widget("agreement", "medium")],
  large: [widget("opinion", "large"), widget("decisions", "large"), widget("trust", "large"), widget("voices", "large")],
};
const openOn = (runs: FakeRun[], size: WidgetSize, colorScheme: "light" | "dark" = "light"): Promise<App> =>
  openResults(
    { runs, size: { width: 1180, height: size === "large" ? 1100 : 780 } },
    { colorScheme, storage: storedLayout(layouts[size]) },
  );
const nameOf = (app: App, id: string): string => app.accessibility(`id:${id}`)?.name ?? "";

test("a decision that eleven of 24 left open is no clear result at any size", async () => {
  const small = await openOn([split], "small");
  await openRun(small, split.name);
  await small.waitFor("id:open-decisions-1 >> text:11 of 24 left out");
  await small.waitFor("id:open-decisions-1 >> text:/13 of 13$/");
  expect(nameOf(small, "open-decisions-1")).toContain("Be careful. Left out: 11 of 24 people. 10 gave no clear answer and 1 did not reply.");
  await small.waitFor("id:open-support >> text:2 left out");
  expect(nameOf(small, "open-support")).toContain("Left out: 2 of 24 people. 1 gave no clear answer and 1 did not reply.");
  expect(nameOf(small, "open-support")).not.toContain("Be careful");
  // Whoever did not reply is missing from every question of the poll, which is no doubt by itself.
  await small.waitFor("id:open-decisions-2 >> text:1 left out");
  expect(nameOf(small, "open-decisions-2")).not.toContain("Be careful");
  await small.waitFor("id:doubts >> text:11 of 24 people gave no clear answer to “What would you do on the first Saturday?” They are left out of the shares, so the real split may differ.");

  const medium = await openOn([split], "medium");
  await openRun(medium, split.name);
  await medium.waitFor("id:open-decisions-1 >> text:11 of 24 left out: 10 unclear, 1 no reply");
  await medium.waitFor("id:open-support >> text:1 unclear, 1 no reply");
  await medium.waitFor("id:open-opinion >> text:1 unclear, 1 no reply");
  await medium.waitFor("id:open-trust >> text:13 of 24");

  const large = await openOn([split], "large");
  await openRun(large, split.name);
  await large.waitFor("id:open-decisions-all >> text:11 of 24 left out");
  expect(nameOf(large, "open-decisions-all")).toContain("Be careful.");
  await large.waitFor("id:open-opinion >> text:1 unclear, 1 no reply");
}, 60_000);

test("the details count who is behind a number, and say what unclear means", async () => {
  const app = await openOn([split], "small");
  await openRun(app, split.name);
  const cells = () => app.texts();
  await app.press("id:open-support");
  await app.waitFor("id:widget-detail >> text:/^Unclear answers could not be read as a position on the statement, even when asked twice/");
  expect(cells().join(" ")).toContain("Final poll 24 22 1 1");
  expect(cells().join(" ")).toContain("First answers 24 21 2 1");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("id:open-decisions-1");
  await app.waitFor("id:doubt >> text:/They are left out of the shares.*Of everyone asked, 54%, 13 of 24, are known to have chosen/");
  expect(cells().join(" ")).toContain("Final poll 24 13 10 1");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("id:open-trust");
  await app.waitFor("id:widget-detail >> text:/^Clear answers to /");
  await app.waitFor("id:widget-detail >> text:Left out: 10 unclear, 1 no reply.");
}, 60_000);

test("while nobody is missing, one line counts the answers in place of the table", async () => {
  const app = await openOn([everyone], "small");
  await openRun(app, everyone.name);
  for (const id of ["support", "decisions-1"]) {
    await app.press(`id:open-${id}`);
    await app.waitFor("id:widget-detail >> text:24 of 24 gave a clear answer.");
    expect(app.count("id:response-counts")).toBe(0);
    expect(app.count("id:widget-detail >> text:/^Unclear/")).toBe(0);
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-detail", { state: "gone" });
  }
}, 60_000);

test("someone without a clear view has a state of their own, which is not Neutral", async () => {
  const app = await openResults({ runs: [split] });
  await openRun(app, split.name, "Simulation");
  await atPoint(app, "Final poll");
  await app.waitFor("text:2 no clear view");
  await app.waitFor("text:11 of 24 left out: 10 unclear, 1 no reply");
  await app.waitFor("text:1 unclear, 1 no reply");
  await app.press("text:People");
  await app.press("role:button[/^Ada Aalto, .*, no clear view$/]");
  await app.waitFor("id:person-details");
  await app.waitFor("role:image[/^View over time\\. First answers: no clear view, .*Final poll: no clear view$/]");
  await app.waitFor("role:image[No clear view]");
}, 60_000);

test("a run where nobody took a side still shows its outcomes", async () => {
  const app = await openOn([noViews], "small");
  await openRun(app, noViews.name);
  await app.waitFor("id:open-support >> text:Nobody gave a clear answer: 24 unclear");
  await app.waitFor("id:open-decisions-1 >> text:/of 24/");
  // Support says it once, for all that is made of the views.
  await app.waitFor("id:left-out-widgets >> text:/(Agreement.*Minds changed|Minds changed.*Agreement).*\\(nobody gave a clear answer\\)/");
  for (const widget of ["changed", "agreement"]) expect(app.shows(`id:open-${widget}`)).toBe(false);
  await app.press("role:tab[Simulation]");
  await app.waitFor("text:24 no clear view");
  await app.waitFor("id:outputs >> text:Nobody gave a clear answer: 24 unclear");
}, 60_000);

test("checks of a run that stopped count its first answers, as Decisions does", async () => {
  for (const size of ["medium", "large"] as const) {
    const app = await openOn([stopped], size);
    await openRun(app, stopped.name);
    await app.waitFor("id:open-trust >> text:13 of 24");
    expect(app.count("id:open-trust >> text:Nobody")).toBe(0);
    if (size === "medium") await app.waitFor("id:open-decisions-1 >> text:11 of 24 left out");
    else await app.waitFor("id:open-decisions-all >> text:11 of 24 left out");
    await app.press("id:open-trust");
    await app.waitFor("id:widget-detail >> text:/^Clear first answers to /");
    await app.waitFor("id:widget-detail >> text:Left out: 10 unclear, 1 no reply.");
  }
  // The open question is for the final poll, so nothing is claimed about it.
  const clear: FakeRun = { ...stopped, name: "Stopped, all clear", unclear: {} };
  const app = await openOn([clear], "medium");
  await openRun(app, clear.name);
  await app.press("id:open-trust");
  await app.waitFor("id:widget-detail >> text:1 question was not asked. Everyone gave a clear answer to the others.");
  expect(app.count("text:/^Every question got a clear answer/")).toBe(0);
}, 120_000);

test("the first answers and who is missing from them share a line, and leave room for the answers", async () => {
  const app = await openOn([stopped], "medium");
  await openRun(app, stopped.name);
  const widget = "id:open-decisions-1";
  await app.waitFor(`${widget} >> text:First answers`);
  expect(app.count(`${widget} >> text:/^\\d+% · \\d+$/`)).toBe(4);
  const level = (selector: string) => app.layout(selector)!.y;
  expect(Math.abs(level(`${widget} >> text:First answers`) - level(`${widget} >> text:11 of 24 left out`)) <= 1).toBe(true);
}, 60_000);

test("figures stand level beside a question on two lines, in one size", async () => {
  const app = await openOn([split], "small");
  await openRun(app, split.name);
  const figures = [["support", "68%"], ["decisions-1", "100%"], ["decisions-2", "/^\\d\\.\\d of 10$/"], ["trust", "/^3 warnings$/"], ["changed", "/ of 21$/"]];
  await app.waitFor("id:open-decisions-1 >> text:13 of 13");
  const boxes = figures.map(([id, text]) => {
    const box = app.layout(`id:open-${id} >> text:${text}`);
    if (!box) throw new Error(`${id} has no figure ${text}`);
    return box;
  });
  expect(new Set(boxes.map(({ y }) => Math.round(y))).size).toBe(1);
  expect(new Set(boxes.map(({ height }) => Math.round(height))).size).toBe(1);
}, 60_000);

test("a run where nobody was clear says so in one line, and Checks lists the questions", async () => {
  // Without a single clear answer there is no final poll to go by, so such a run fails.
  const silent: FakeRun = { name: "Nobody answered", silent: true, outcomes: 2, status: "failed", reached: 6 };
  const onlyOpen: FakeRun = { name: "Only the open question", silent: true };
  const app = await openOn([silent, onlyOpen, noViews], "small");
  await openRun(app, silent.name);
  await app.waitFor("id:doubts >> text:Nobody gave a clear answer to any question, so there are no results.");
  expect(app.count("id:doubts >> text:/./")).toBe(1);
  await app.waitFor("id:open-support >> text:/^Nobody gave a clear answer/");
  expect(app.count("text:No result")).toBe(0);
  await app.press("id:open-trust");
  await app.waitFor("id:widget-detail >> text:/^Clear first answers to /");
  await app.waitFor("id:widget-detail >> text:0 of 28");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  // Several questions without an answer are one line, and one of them has the engine's words.
  await app.press("role:treeitem[Harbour district]");
  await openRun(app, onlyOpen.name);
  await app.waitFor("id:doubts >> text:Nobody gave a clear answer on the statement or to 2 questions, so they have no results. Checks lists them.");
  expect(app.count("id:doubts >> text:/./")).toBe(1);
  expect(app.count("text:No result")).toBe(0);
  await app.waitFor("id:open-trust >> text:28 of 28 answered something");
  await app.press("role:treeitem[Harbour district]");
  await openRun(app, noViews.name);
  await app.waitFor("id:doubts >> text:Nobody gave a clear answer on whether they support the statement, so there is no result for it.");
  expect(app.count("text:/^Nobody gave a clear answer to any question/")).toBe(0);
}, 120_000);

test("Checks says how many of its lines it leaves out, at every size that has a list", async () => {
  const onlyOpen: FakeRun = { name: "Only the open question", silent: true };
  const going: FakeRun = { name: "Halfway", status: "running", reached: 3, unclear: { views: 2 } };
  for (const size of ["medium", "large"] as const) {
    const app = await openOn([onlyOpen, going], size);
    for (const { name } of [onlyOpen, going]) {
      await app.press(`role:treeitem[/^${name}/]`);
      await app.waitFor(`role:header[${name}]`);
      const rest = "id:open-trust >> text:/^and \\d+ more/";
      await app.waitFor(rest);
      expect(pastTheirWidget(app, ["trust"])).toEqual([]);
    }
  }
}, 60_000);

test("Checks tells which question nobody was clear on, whole on the widget too", async () => {
  const onlyOpen: FakeRun = { name: "Only the open question", silent: true };
  for (const size of ["medium", "large"] as const) {
    const app = await openOn([onlyOpen], size);
    await openRun(app, onlyOpen.name);
    const line = `id:open-trust >> text:/What would you do on the first Saturday\\?/`;
    await app.waitFor(line);
    // A name that was cut has a tooltip, which would say it a second time.
    await app.hover(line);
    await app.clock!.runFor(TOOLTIP_WAIT);
    expect(app.count(line)).toBe(1);
    // More than one line of 16 points.
    const { width, height } = app.layout(line)!;
    expect(height >= 32).toBe(true);
    const text = app.texts().find((one) => one.includes("What would you do on the first Saturday?"))!;
    expect(textWidth(text, 13) <= (width * height) / 16).toBe(true);
    expect(pastTheirWidget(app, ["trust"])).toEqual([]);
  }
}, 60_000);

test("first answers in doubt are marked in the detail, and nowhere above the widgets", async () => {
  // Two of 20 were missing at first, which is a tenth, and one at the end.
  const run: FakeRun = { name: "Doubt at first", people: 20, drift: 0.6, unclear: { views: 1 } };
  const app = await openOn([run], "small");
  await openRun(app, run.name);
  await app.waitFor("id:open-support >> text:1 left out");
  expect(app.count("id:doubts")).toBe(0);
  await app.press("id:open-support");
  await app.waitFor("id:response-counts >> role:image[First answers: in doubt]");
  expect(app.count("id:response-counts >> role:image[Final poll: in doubt]")).toBe(0);
  expect(app.count("id:doubt")).toBe(0);
  await app.waitFor("id:response-counts >> text:Enough people are missing to change the result");
}, 60_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`pictures of answers that could not be read, ${colorScheme}`, async () => {
    const runs = [everyone, split, noViews, stopped];
    for (const [short, run] of [["split", split], ["noviews", noViews], ["stopped", stopped]] as const) {
      for (const size of ["small", "medium", "large"] as const) {
        const app = await openOn(runs, size, colorScheme);
        await openRun(app, run.name);
        await app.waitFor("id:open-trust");
        await shootStill(app, `results-unclear-${short}-${size}-${colorScheme}`);
        if (size !== "small") continue;
        for (const id of ["support", "decisions-1", "trust"]) {
          await app.press(`id:open-${id}`);
          await app.waitFor("id:widget-detail");
          await shootStill(app, `results-unclear-${short}-detail-${id}-${colorScheme}`);
          await app.press("role:button[Done]");
          await app.waitFor("id:widget-detail", { state: "gone" });
        }
        await app.press("role:tab[Simulation]");
        await atPoint(app, run === stopped ? "Round 4" : "Final poll");
        await shootStill(app, `results-unclear-${short}-simulation-${colorScheme}`);
        await app.press("text:People");
        await app.press("role:button[/^Ada Aalto, /]");
        await app.waitFor("id:person-details");
        await shootStill(app, `results-unclear-${short}-person-${colorScheme}`);
      }
    }
    const app = await openResults({ runs: [everyone, split], size: { width: 1180, height: 1000 } }, { colorScheme });
    await app.waitFor("id:comparison");
    await shootStill(app, `results-unclear-space-${colorScheme}`);
  }, 300_000);
}

test("the details of support say once that there is no result", async () => {
  const app = await openOn([noViews], "small");
  await openRun(app, noViews.name);
  await app.press("id:open-support");
  await app.waitFor("id:widget-detail >> text:/^Nobody gave a clear answer on whether/");
  await app.waitFor("id:response-counts");
  expect(app.count("id:widget-detail >> text:/^Nobody gave/")).toBe(1);
  expect(app.count("id:widget-detail >> text:/^Enough people are missing/")).toBe(0);
}, 60_000);
