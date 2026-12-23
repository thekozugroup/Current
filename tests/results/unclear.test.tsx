/** People whose answers could not be read: what every place says about them, with pictures in light and dark. */
import { expect, test, type App } from "nsh/test";
import { type Widget, writeLayout, type WidgetSize } from "../../src/pages/simulation/dashboard/layout";
import { shoot } from "../shoot";
import type { FakeRun } from "./fake-results";
import { atPoint, openResults, openRun } from "./open-results";

/** Everyone who said something clear chose the first option. Eleven others are in no share. */
const split: FakeRun = { name: "Thirteen clear answers", people: 24, unclear: { views: 2, noReply: 1, outcome: 11 } };
const noViews: FakeRun = { name: "Nobody takes a side", people: 24, unclear: { views: 24 } };
const stored: FakeRun = { name: "Stored before the counts", people: 24, uncounted: true };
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
    { colorScheme, storage: { "dashboard.layout": writeLayout(layouts[size]) } },
  );
const nameOf = (app: App, id: string): string => app.accessibility(`id:${id}`)?.name ?? "";

test("a decision that eleven of 24 left open is no clear result at any size", async () => {
  const small = await openOn([split], "small");
  await openRun(small, split.name);
  await small.waitFor("id:open-decisions-1 >> text:11 of 24 left out");
  await small.waitFor("id:open-decisions-1 >> text:/13 of 13$/");
  expect(nameOf(small, "open-decisions-1")).toContain("Be careful. Left out: 11 of the 24 people asked. 11 gave no clear answer.");
  await small.waitFor("id:open-support >> text:2 left out");
  expect(nameOf(small, "open-support")).toContain("Left out: 2 of the 24 people asked. 1 gave no clear answer and 1 did not reply.");
  expect(nameOf(small, "open-support")).not.toContain("Be careful");
  expect(small.count("id:open-decisions-2 >> text:/left out/")).toBe(0);
  await small.waitFor("id:doubts >> text:/^11 of 24 people gave no clear answer to .*so the real split may differ\\.$/");

  const medium = await openOn([split], "medium");
  await openRun(medium, split.name);
  await medium.waitFor("id:open-decisions-1 >> text:11 of 24 left out: 11 unclear");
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
  await app.waitFor("id:widget-detail >> text:/^Unclear means that the person answered, .* even after being asked a second time/");
  expect(cells().join(" ")).toContain("Final poll 24 22 1 1");
  expect(cells().join(" ")).toContain("First answers 24 21 2 1");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("id:open-decisions-1");
  await app.waitFor("id:doubt >> text:/They are left out of the shares.*Of everyone asked, 54%, 13 of 24, are known to have chosen/");
  expect(cells().join(" ")).toContain("Final poll 24 13 11 0");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("id:open-trust");
  await app.waitFor("id:widget-detail >> text:/^Clear answers to /");
  await app.waitFor("id:widget-detail >> text:Left out: 11 unclear.");
}, 60_000);

test("someone without a clear view has a state of their own, which is not Neutral", async () => {
  const app = await openResults({ runs: [split] });
  await openRun(app, split.name, "Simulation");
  await atPoint(app, "Final poll");
  await app.waitFor("text:2 no clear view");
  await app.waitFor("text:11 of 24 left out: 11 unclear");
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
  await app.waitFor("id:open-changed >> text:Nobody gave a clear view both before and after");
  await app.waitFor("id:open-agreement >> text:Nobody gave a clear answer");
  await app.press("role:tab[Simulation]");
  await app.waitFor("text:24 no clear view");
  await app.waitFor("id:outputs >> text:Nobody gave a clear answer: 24 unclear");
}, 60_000);

test("the table and the comparison name who is missing, and an old run shows nothing extra", async () => {
  const app = await openResults({ runs: [everyone, split] });
  await app.waitFor("text:2 left out");
  // Only what the core calls in doubt is a caution, which says how many were asked.
  await app.waitFor("text:11 of 24 left out");
  await app.waitFor("id:comparison >> text:Too many answers are missing to call this a clear difference");
  expect(app.count("id:comparison >> text:/^The difference (is larger|could be)/")).toBe(1);
  await app.waitFor("id:comparison >> text:/^2 of 24 left out in .Thirteen clear answers. \\(1 unclear, 1 no reply\\)/");
  await app.waitFor("id:comparison >> text:/^11 of 24 left out in .Thirteen clear answers. \\(11 unclear\\)\\.$/");
  // What that means for the comparison is the engine's to say, once.
  expect(app.count("id:comparison >> text:/People without a clear answer could explain the difference in the answers to .What would you do on the first Saturday\\?.\\.$/")).toBe(1);
  expect(app.count("text:/real difference may/")).toBe(0);

  const old = await openResults({ runs: [stored, { ...stored, name: "Another" }] });
  await old.waitFor("id:comparison");
  expect(old.count("text:/left out/")).toBe(0);
  await openRun(old, stored.name);
  await old.press("id:open-decisions-all");
  await old.waitFor("id:widget-detail >> text:How this is measured");
  expect(old.count("id:response-counts")).toBe(0);
  expect(old.count("text:/^Unclear means/")).toBe(0);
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
  await app.waitFor("id:response-counts >> text:Marked where enough people are missing to change what the numbers say");
}, 60_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`pictures of answers that could not be read, ${colorScheme}`, async () => {
    const runs = [everyone, split, noViews, stored];
    for (const [short, run] of [["split", split], ["noviews", noViews], ["old", stored]] as const) {
      for (const size of ["small", "medium", "large"] as const) {
        const app = await openOn(runs, size, colorScheme);
        await openRun(app, run.name);
        await app.waitFor("id:open-trust");
        await app.wait(400);
        await shoot(app, `results-unclear-${short}-${size}-${colorScheme}`);
        if (size !== "small") continue;
        for (const id of ["support", "decisions-1", "trust"]) {
          await app.press(`id:open-${id}`);
          await app.waitFor("id:widget-detail >> text:How this is measured");
          await app.wait(300);
          await shoot(app, `results-unclear-${short}-detail-${id}-${colorScheme}`);
          await app.press("role:button[Done]");
          await app.waitFor("id:widget-detail", { state: "gone" });
        }
        await app.press("role:tab[Simulation]");
        await atPoint(app, "Final poll");
        await app.wait(400);
        await shoot(app, `results-unclear-${short}-simulation-${colorScheme}`);
        await app.press("text:People");
        await app.press("role:button[/^Ada Aalto, /]");
        await app.waitFor("id:person-details");
        await app.wait(300);
        await shoot(app, `results-unclear-${short}-person-${colorScheme}`);
      }
    }
    const app = await openResults({ runs: [everyone, split], size: { width: 1180, height: 1000 } }, { colorScheme });
    await app.waitFor("id:comparison");
    await app.wait(400);
    await shoot(app, `results-unclear-space-${colorScheme}`);
  }, 300_000);
}
