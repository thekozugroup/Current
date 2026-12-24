/** What a person must not misread: results that should not be used, people a run did not get to, changes that may be chance, and what was left out. */
import { expect, test, type App } from "nsh/test";
import { sizesOf, type Widget, type WidgetSize } from "../../src/pages/simulation/dashboard/layout";
import { safeWidth, textWidth } from "../../src/ui";
import { shootStill } from "../shoot";
import type { FakeRun } from "./fake-results";
import { openResults, openRun, storedLayout, TOOLTIP_WAIT } from "./open-results";

/** Stopped while it asked its only poll, with an eighth of the people still to come. */
const stopped: FakeRun = { name: "Stopped while asking", people: 24, rounds: 0, status: "cancelled", phase: "baseline", reached: 0, notReached: 3, unclear: { views: 2, noReply: 1 } };
/** The same with so many to come that the engine says not to use it. */
const unusable: FakeRun = { ...stopped, name: "Stopped too early", notReached: 9 };
const calm: FakeRun = { name: "Little movement", people: 60, drift: 0 };
const moved: FakeRun = { name: "Much movement", people: 60, drift: 1.2 };
/** The model wrote the example from its prompt back so often that the result is worth nothing, and its people repeat each other. */
const copies: FakeRun = { name: "Copied the example", people: 20, rounds: 0, copied: 5, repeated: 0.25 };
/** Two copies among many answers can be chance, and a fifth of the posts may repeat each other. */
const fewCopies: FakeRun = { name: "Two copies", people: 40, rounds: 0, copied: 2, repeated: 0.2 };
/** Views, moods, posts and sentences are missing, each in its own place. */
const gaps: FakeRun = {
  name: "Gaps everywhere", people: 24, unclear: { views: 4, mood: 5 }, unsorted: { posts: 12, answers: 3 }, leftOut: 2,
};
const unsaved: FakeRun = { name: "Disk full", status: "running", phase: "report", reached: 7, unsaved: true };

const widget = (kind: Widget["kind"], size: WidgetSize, outcome: number | null = null): Widget => ({ kind, size, outcome });
const shown = (widgets: Widget[]) => ({ storage: storedLayout(widgets) });
const nameOf = (app: App, id: string): string => app.accessibility(`id:${id}`)?.name ?? "";
async function openDetail(app: App, id: string): Promise<void> {
  await app.press(`id:open-${id}`);
  await app.waitFor("id:widget-detail");
}
async function close(app: App): Promise<void> {
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
}

test("a result that should not be used says so before any number", async () => {
  const app = await openResults({ runs: [unusable, stopped] }, shown([widget("trust", "small"), widget("support", "small")]));
  await openRun(app, unusable.name);
  const words = "text:Only 14 of 24 people are behind the final numbers. Do not use this result.";
  await app.waitFor(`id:doubts >> ${words}`);
  expect(app.layout(`id:doubts >> ${words}`)!.y < app.layout("id:open-support")!.y).toBe(true);
  // One line stands for the questions, which matter no more.
  await app.waitFor("id:doubts >> text:The statement and 3 questions have missing answers. Checks lists them.");
  expect(app.count("id:doubts >> text:/people gave no clear answer/")).toBe(0);
  await app.waitFor("id:open-trust >> text:Do not use this result");
  // The page has said it, so the widgets give the count without another mark.
  await app.waitFor("id:open-support >> text:/left out$/");
  expect(app.shows("id:widget-grid >> id:caution")).toBe(false);
  await app.press("role:treeitem[Stopped while asking]");
  await app.waitFor("id:doubts");
  expect(app.count("text:/Do not use this result/")).toBe(0);
  await app.waitFor("id:widget-grid >> id:caution >> nth=0");
}, 60_000);

test("a model that copied the example is told above the numbers, in the checks and in the list", async () => {
  const app = await openResults({ runs: [copies, fewCopies] }, shown([widget("trust", "small"), widget("support", "small")]));
  // Its row in the space says so in place of the numbers, and the other row has its numbers.
  await app.waitFor("text:Do not use this result");
  expect(app.count("text:Do not use this result")).toBe(1);
  expect(app.accessibility(`role:button[Open ${copies.name}]`)?.description).toContain("Do not use this result");
  await openRun(app, copies.name);
  const words = "id:doubts >> text:/^5 of \\d+ answers copy the example from the prompt\\. Do not use this result\\. Try a larger model\\.$/";
  await app.waitFor(words);
  expect(app.layout(words)!.y < app.layout("id:open-support")!.y).toBe(true);
  await app.waitFor("id:open-trust >> text:Do not use this result");
  await openDetail(app, "trust");
  await app.waitFor("id:widget-detail >> text:Copies of the example");
  await app.waitFor("id:widget-detail >> text:The model repeated the format it was shown instead of answering.");
  await app.waitFor("id:widget-detail >> text:25% of posts nearly repeat an earlier one.");
  await close(app);

  await app.press(`role:treeitem[${fewCopies.name}]`);
  await openDetail(app, "trust");
  await app.waitFor("id:widget-detail >> text:Copies of the example");
  expect(app.count("text:/copy the example from the prompt|nearly repeat an earlier one|Do not use this result/")).toBe(0);
}, 60_000);

test("people a stopped run did not ask are counted as missing", async () => {
  const app = await openResults({ runs: [stopped] }, shown([widget("support", "medium"), widget("support", "small")]));
  await openRun(app, stopped.name);
  await app.waitFor("id:open-support >> text:6 of 24 left out");
  expect(nameOf(app, "open-support")).toContain("Left out: 6 of 24 people. 2 gave no clear answer, 1 did not reply and 3 were not asked.");
  await app.waitFor("text:Stopped during the first answers");
  await openDetail(app, "support");
  await app.waitFor("id:response-counts >> text:Not asked");
  await app.waitFor("id:doubt >> text:/The run ended before it asked 3 more\\. .*Of everyone, \\d+%, \\d+ of 24, are known to support/");
}, 60_000);

test("a change that may be chance says so, and its detail says why wherever it is shown", async () => {
  const widgets = [widget("support", "medium"), widget("sentiment", "medium"), widget("segments", "large"), widget("changed", "small"), widget("decisions", "large")];
  const app = await openResults({ runs: [calm, moved] }, shown(widgets));
  await openRun(app, calm.name);
  await app.waitFor("id:open-support >> text:/^(Up|Down) \\d+ points?, may be chance$/");
  await app.waitFor("id:open-sentiment >> text:/(may be chance|^No clear change)$/");
  await app.waitFor("id:open-segments >> text:/may be chance$/");
  await app.waitFor("id:open-changed >> text:/^May be chance/");
  await openDetail(app, "support");
  await app.waitFor("id:widget-detail >> text:/points? since the first answers\\. This may be chance\\. People answer a little differently each time they are asked\\.$/");
  await close(app);
  await openDetail(app, "segments");
  await app.waitFor("id:widget-detail >> text:/(may be chance\\.|May be chance: .*) People answer a little differently each time they are asked\\.$/");
  await close(app);
  // Each question says it of its own changes, and one of them why.
  await openDetail(app, "decisions-all");
  await app.waitFor("id:widget-detail >> text:/may be chance/i >> nth=0");
  expect(app.count("id:widget-detail >> text:/may be chance.* People answer a little differently each time they are asked\\.$/i")).toBe(1);
  expect(app.count("id:widget-detail >> text:/^Small changes/")).toBe(0);
  await close(app);

  await app.press("role:treeitem[Much movement]");
  await app.waitFor("id:open-support >> text:/^Up \\d+ points since the first answers$/");
  await app.waitFor("id:open-segments >> text:/^Change\\s+in points$/");
  await app.waitFor("id:open-segments >> text:/^\\+\\d+$/");
  expect(app.count("id:open-support >> text:/chance/")).toBe(0);
  expect(app.count("id:open-changed >> text:/May be chance/")).toBe(0);
}, 60_000);

test("moods, themes, answers in free text and the report say what they leave out", async () => {
  const widgets = [widget("sentiment", "small"), widget("tone", "small"), widget("themes", "large"), widget("decisions", "small", 2), widget("report", "large"), widget("agreement", "small")];
  const app = await openResults({ runs: [gaps] }, shown(widgets));
  await openRun(app, gaps.name);
  for (const [id, missing] of [["sentiment", 5], ["tone", 5], ["agreement", 4]]) {
    await app.waitFor(`id:open-${id} >> text:${missing} of 24 left out`);
  }
  for (const id of ["sentiment", "tone"]) {
    await openDetail(app, id);
    await app.waitFor("id:doubt >> text:/^Up to 5 of 24 people gave no clear answer on their mood or emotion\\. They are left out of those numbers\\.$/");
    await close(app);
  }
  await openDetail(app, "themes");
  await app.waitFor("id:doubt >> text:/^12 of \\d+ posts could not be sorted into themes\\. The shares of the themes leave them out\\.$/");
  await app.waitFor("id:widget-detail >> text:/, but many views are missing$/");
  await close(app);
  await openDetail(app, "decisions-3");
  await app.waitFor("id:doubt >> text:/^3 of 24 answers could not be sorted into groups\\./");
  await app.waitFor("id:widget-detail >> text:Not sorted");
  await app.waitFor("id:widget-detail >> text:Other answers");
  await close(app);
  await openDetail(app, "report");
  await app.waitFor("id:widget-detail >> text:/2 sentences were left out: their numbers are not in the results\\.$/");
}, 60_000);

test("a run that is over but not saved shows why, and offers no Stop", async () => {
  const app = await openResults({ runs: [unsaved, { ...unsaved, name: "Held up", heldUp: true }, { name: "Still working", status: "running", reached: 3 }] });
  await openRun(app, unsaved.name);
  await app.waitFor("id:end-not-saved >> text:This run is not saved yet because the disk is full. Free some space and Current will save it.");
  expect(app.count("role:button[Stop…]")).toBe(0);
  expect(app.count("role:progressbar[Progress of the run]")).toBe(0);
  await app.press("role:treeitem[/^Held up/]");
  await app.waitFor("id:end-not-saved >> text:/^This run is not saved yet because another program is using Current’s data\\./");
  await app.press("role:treeitem[/^Still working/]");
  await app.waitFor("role:button[Stop…]");
  await app.waitFor("role:progressbar[Progress of the run]");
}, 60_000);

/** What a widget says to be careful with, why it has no more, and who is missing. Not a question, which may take more than its lines. */
const caveats = /chance|clear change|missing|left out|unclear|no reply|not asked|forecast|^Stopped|^After |^First answers(, |$)|^First: |^People who/i;
test("no caveat, reason or count of who is missing is cut on a widget, whatever its size", async () => {
  const split: FakeRun = { name: "Thirteen clear answers", people: 24, unclear: { views: 2, noReply: 1, outcome: 11 } };
  const early: FakeRun = { ...split, name: "Stopped early", status: "cancelled", reached: 4 };
  const kinds = ["support", "sentiment", "changed", "agreement", "tone", "segments", "trust", "opinion"] as const;
  const layouts: Record<WidgetSize, Widget[]> = {
    small: [...kinds.map((kind) => widget(kind, "small")), widget("decisions", "small", 0), widget("decisions", "small", 1)],
    medium: [...kinds.map((kind) => widget(kind, "medium")), widget("decisions", "medium", 0), widget("decisions", "medium", 1)],
    large: [widget("decisions", "large"), widget("segments", "large"), widget("trust", "large"), widget("opinion", "large"), widget("sentiment", "large")],
  };
  const cut: string[] = [];
  const unread: string[] = [];
  for (const [size, widgets] of Object.entries(layouts)) {
    const app = await openResults({ runs: [calm, gaps, split, early], size: { width: 1180, height: 1700 } }, shown(widgets.filter((one) => sizesOf(one).includes(one.size))));
    for (const { name } of [calm, gaps, split, early]) {
      await app.press(`role:treeitem[/^${name}/]`);
      await app.waitFor(`role:header[${name}]`);
      await app.waitFor("id:open-trust");
      const cautions = "id:widget-grid >> text:/./";
      const texts = Array.from({ length: app.count(cautions) }, (_, nth) => `${cautions} >> nth=${nth}`);
      await app.hover("text:Spaces");
      await app.clock!.runFor(TOOLTIP_WAIT);
      const quiet = app.texts().length;
      let looked = 0;
      for (const text of texts) {
        const words = app.accessibility(text)?.name ?? "";
        if (!caveats.test(words)) continue;
        looked += 1;
        const said = app.texts().filter((one) => one === words).length;
        await app.hover(text);
        await app.clock!.runFor(TOOLTIP_WAIT);
        const { width, height } = app.layout(text)!;
        const lines = Math.round(height / 16);
        // A text that was cut has a tooltip that says it again. A short last line can pass for one, but not on lines with much room.
        const roomy = lines > 1 && textWidth(words, 12) * 1.1 < width * lines * 0.85;
        const again = !roomy && app.texts().filter((one) => one === words).length > said;
        // In a widget with a tooltip of its own that one is shown instead. There a text has to fit in the widest font.
        const other = app.texts().length > quiet && app.texts().at(-1) !== words;
        const wide = safeWidth(words, height > 15 * lines ? 13 : 12) > width * lines * (lines > 1 ? 0.95 : 1);
        if (again || (other && wide)) cut.push(`${name}, ${size}: ${words}`);
      }
      if (looked === 0) unread.push(`${name}, ${size}`);
    }
  }
  expect(cut).toEqual([]);
  expect(unread).toEqual([]);
}, 400_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`pictures of what must not be misread, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [unusable, calm, gaps, unsaved], size: { width: 1180, height: 1000 } }, { colorScheme });
    for (const [run, name] of [[unusable, "unusable"], [calm, "noise"], [gaps, "gaps"], [unsaved, "unsaved"]] as const) {
      await app.press(`role:treeitem[/^${run.name}/]`);
      await app.waitFor("id:overview");
      await shootStill(app, `results-caution-${name}-${colorScheme}`);
    }
    await app.press(`role:treeitem[/^${gaps.name}/]`);
    for (const id of ["support", "sentiment", "themes"]) {
      await openDetail(app, id);
      await shootStill(app, `results-caution-${id}-detail-${colorScheme}`);
      await close(app);
    }
  }, 400_000);
}
