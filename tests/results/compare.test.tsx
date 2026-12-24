/** The page of a space: its table, and two of its simulations compared. With pictures: `nsh test --target linux`. */
import { textWidth } from "../../src/ui/cut";
import { expect, open, test, type App } from "nsh/test";
import { choose } from "../open-fake";
import { pressAndSee, shoot, shootStill } from "../shoot";
import { comparison as engine } from "./engine-sentences";
import type { FakeRun } from "./fake-results";
import { openResults, openRun } from "./open-results";

const week: FakeRun = { name: "Close the street all week", people: 100, drift: -0.5 };
const weekends: FakeRun = { name: "Close the street at weekends", people: 100, drift: 0.8 };
/** A third never replied, so the engine marks its result as one not to use. */
const unusable: FakeRun = { name: "Close it at night", people: 24, unclear: { views: 9, noReply: 9 } };
const split: FakeRun = { name: "Thirteen clear answers", people: 24, unclear: { views: 2, noReply: 1, outcome: 11 } };

/** Two in which everyone ends in favour, and as many chose the first answer to a question as the second. */
const same: FakeRun[] = [1, 2].map((nth) => ({ name: `All in favour ${nth}`, people: 24, drift: 6, tied: true }));

/** Opens the app as a menu asks to compare the first of these, which leads to the page of their space. */
async function askToCompare(runs: FakeRun[]): Promise<App> {
  const size = { width: 1180, height: 780 };
  const app = await open("./CompareApp.tsx", { platform: "linux", ...size, storage: { "test.setting": JSON.stringify({ size, runs }), "test.compare": "run-1" } });
  await app.waitFor("id:support-difference");
  return app;
}
const isAtTop = (app: App): boolean => Math.abs(app.layout("id:compare")!.y - app.layout("id:space-page")!.y) <= 1;

const comparison = "id:comparison >> ";
const clear = "Larger than chance among these people would explain";

async function compare(app: App, from: string, to: string): Promise<void> {
  // One that is chosen on the other side cannot be chosen here.
  await app.press("id:compare-a");
  await choose(app, `role:option[${from}]`);
  await app.press("id:compare-b");
  await choose(app, `role:option[${to}]`);
}

test("the comparison says whether a difference is clear, for support and for every answer", async () => {
  const app = await openResults({ runs: [week, weekends, { name: "Buses", people: 24, drift: 0.7 }] });
  await app.waitFor("id:support-difference >> text:The difference could be chance");
  await compare(app, week.name, weekends.name);
  await app.waitFor(`id:support-difference >> text:${clear}`);
  expect(app.count("id:support-difference >> text:/^\\+\\d+ points$/")).toBe(1);
  await app.waitFor(`${comparison}text:/, 95% interval [+−]\\d+ to [+−]\\d+$/`);
  // Four options and two sides for each: a difference never stands without its interval.
  const verdicts = app.count(`${comparison}text:/^[+−]?[\\d.]+ to [+−]?[\\d.]+, (more than|could be) chance$/`);
  expect(verdicts >= 5).toBe(true);
}, 120_000);

test("with several factors changed, or none, the comparison says how far its numbers can be read", async () => {
  const setup = { closure: "Every day", buses: "Free after 18", seed: 7 };
  const runs: FakeRun[] = [
    { ...week, setup },
    { ...weekends, setup: { closure: "Weekends only", buses: "Free all day", seed: 7 } },
    { name: "Every day, run again", people: 100, setup },
  ];
  const app = await openResults({ runs });
  await compare(app, week.name, weekends.name);
  await app.waitFor(`${comparison}text:Closure: Every day → Weekends only`);
  await app.waitFor(`${comparison}text:Buses: Free after 18 → Free all day`);
  // The numbers are there, and so is why none of them belongs to one of the two factors.
  await app.waitFor(`${comparison}text:${clear}`);
  const note = () => app.texts().filter((text) => text.startsWith(engine.severalFactors) || text.startsWith(engine.sameSetupAndSeed));
  expect(note().map((text) => text.slice(0, engine.severalFactors.length))).toEqual([engine.severalFactors]);

  await compare(app, week.name, "Every day, run again");
  await app.waitFor(`${comparison}text:None`);
  expect(app.count(`${comparison}text:/ → /`)).toBe(0);
  expect(note().map((text) => text.slice(0, engine.sameSetupAndSeed.length))).toEqual([engine.sameSetupAndSeed]);
}, 120_000);

test("a scale is compared, and what is not compared has its reason and the way to its answers", async () => {
  const app = await openResults({ runs: [{ ...week, outcomes: 4 }, { ...weekends, outcomes: 3 }] });
  await app.waitFor(`${comparison}role:header[How fair is the plan to people like you?]`);
  await app.waitFor(`${comparison}text:Mean, from 0 to 10`);
  expect(app.count(`${comparison}text:/^\\d+\\.\\d · \\d+ of 100$/`)).toBe(2);
  const left = "id:not-compared >> ";
  await app.waitFor(`${left}text:What is the one thing that would change your mind?`);
  await app.waitFor(`${left}text:Answers in free text are not compared`);
  await app.waitFor(`${left}text:Which opening hours should shops keep?`);
  await app.waitFor(`${left}text:Only “${week.name}” asks this`);
  await app.press(`${left}role:button[Open “${weekends.name}”]`);
  await app.waitFor(`role:header[${weekends.name}]`);
}, 120_000);

test("with a side that must not be used, there is a warning and no number", async () => {
  const app = await openResults({ runs: [week, unusable] });
  await app.waitFor(`id:comparison-unusable >> text:Do not use this comparison. The result of “${unusable.name}” is not usable.`);
  expect(app.count("id:support-difference")).toBe(0);
  expect(app.count(`${comparison}text:/%|points|interval|chance/`)).toBe(0);
  await app.waitFor(`${comparison}text:Changed factors`);
  expect(app.count("id:comparison-unusable >> role:button")).toBe(1);
  await app.press(`id:comparison-unusable >> role:button[Open “${unusable.name}”]`);
  await app.waitFor("role:tabpanel");
}, 120_000);

test("a row whose result must not be used says so in the words of its overview, and has no number", async () => {
  const early: FakeRun = { name: "Stopped too early", people: 24, rounds: 0, status: "cancelled", phase: "baseline", reached: 0, notReached: 9 };
  const stored: FakeRun = { ...unusable, name: "From before it was stored", uncounted: true };
  const app = await openResults({ runs: [week, weekends, early, stored, unusable], size: { width: 1176, height: 776 } });
  const words = "Do not use this result";
  for (const { name } of [unusable, early]) {
    const row = `role:button[Open ${name}]`;
    await app.waitFor(`${row} >> id:caution >> text:${words}`);
    // Who is missing says why, without a second mark.
    expect(app.count(`${row} >> id:caution`)).toBe(1);
    expect(app.count(`${row} >> text:/of 24 left out$/`)).toBe(1);
    expect(app.count(`${row} >> text:/%|points|noise|partial/`)).toBe(0);
    const said = app.accessibility(row)!.description!;
    expect(said.startsWith(`${words}. `)).toBe(true);
    expect(said).toContain("of 24 left out.");
    expect(/%|points|Support|Sentiment|Top choice|partial/.test(said)).toBe(false);
  }
  await app.waitFor(`role:button[Open ${early.name}] >> text:Stopped`);
  // Not known is no verdict: the numbers stand as they do elsewhere.
  for (const { name } of [stored, week]) {
    expect(app.count(`role:button[Open ${name}] >> text:${words}`)).toBe(0);
    expect(app.count(`role:button[Open ${name}] >> text:/%/`) > 0).toBe(true);
  }
  await openRun(app, unusable.name);
  await app.waitFor(`id:open-trust >> text:${words}`);
}, 120_000);

test("the comparison starts with two results that can be used, and the others can still be chosen", async () => {
  const app = await openResults({ runs: [week, weekends, unusable] });
  await app.waitFor("id:support-difference");
  expect(app.count("id:comparison-unusable")).toBe(0);
  await compare(app, week.name, unusable.name);
  await app.waitFor("id:comparison-unusable");
  expect(app.count("id:support-difference")).toBe(0);
}, 120_000);

test("the result of another choice is read out, and so is why there is none", async () => {
  const failure = "The database is busy.";
  const app = await openResults({ runs: [week, weekends, unusable], failing: { "simulations/compare": [failure] } });
  const readOut = (): string[] => Array.from({ length: app.count("id:compare >> role:status") }, (_, nth) => app.accessibility(`id:compare >> role:status >> nth=${nth}`)!.name);
  await app.waitFor("id:comparison-failed");
  expect(readOut()).toEqual([failure]);
  await compare(app, week.name, unusable.name);
  await app.waitFor("id:comparison-unusable");
  expect(readOut()).toEqual([`Do not use this comparison. The result of “${unusable.name}” is not usable.`]);
  await compare(app, week.name, weekends.name);
  await app.waitFor("id:support-difference");
  expect(readOut().length).toBe(1);
  expect(readOut()[0]).toContain(clear);
}, 120_000);

test("the table and the comparison name who is missing, and the table says nothing of a run from before the counts", async () => {
  const everyone: FakeRun = { name: "Everyone clear", people: 24 };
  const app = await openResults({ runs: [everyone, split] });
  // Said once for the row, as a caution where the engine calls one of its results in doubt. The most are missing from its top choice.
  const row = `role:button[Open ${split.name}]`;
  await app.waitFor(`${row} >> id:caution >> text:Up to 11 of 24 left out`);
  // The mark is heard as well as seen.
  await app.waitFor(`${comparison}id:caution >> role:image[Be careful]`);
  expect(app.count(`${row} >> text:/left out/`)).toBe(1);
  expect(app.count(`role:button[Open ${everyone.name}] >> text:/left out/`)).toBe(0);
  await app.waitFor(`${comparison}text:Too many answers are missing to call this a clear difference`);
  expect(app.count(`${comparison}text:/^(Larger than|The difference could be) chance/`)).toBe(1);
  await app.waitFor(`${comparison}text:/^2 of 24 left out in .Thirteen clear answers. \\(1 unclear, 1 no reply\\)/`);
  await app.waitFor(`${comparison}text:/^11 of 24 left out in .Thirteen clear answers. \\(10 unclear, 1 no reply\\)\\.$/`);
  // What that means for the comparison is the engine's to say, once.
  expect(app.count(`${comparison}text:/People without a clear answer could explain the difference in the answers to .What would you do on the first Saturday\\?.$/`)).toBe(1);
  expect(app.count("text:/real difference may/")).toBe(0);

  const stored: FakeRun = { ...split, name: "From before the counts", uncounted: true };
  const old = await openResults({ runs: [stored] });
  await old.waitFor("text:/ of 22$/");
  expect(old.count("text:/left out/")).toBe(0);
  await openRun(old, stored.name);
  await old.waitFor("id:open-decisions-all >> text:11 of 24 left out");
}, 120_000);

test("a row of the table is called by its name and says its numbers, and names fit on one line", async () => {
  const app = await openResults({ runs: [week, split, { name: "Stopped", status: "cancelled", reached: 2 }], size: { width: 1176, height: 776 } });
  const row = `role:button[Open ${split.name}]`;
  await app.waitFor(row);
  const said = app.accessibility(row)!.description!;
  for (const part of ["Support ", "2 left out", "Top choice: ", ", be careful, 11 left out", "24 people, 6 rounds.", "Finished "]) expect(said).toContain(part);
  expect(app.accessibility("role:button[Open Stopped]")!.description!).toContain("Stopped, numbers are partial.");
  const name = app.layout(`role:button[Open ${week.name}] >> text:${week.name}`)!;
  expect(name.height < 20).toBe(true);
}, 120_000);

test("two equal sides have no line that speaks of a difference", async () => {
  const app = await openResults({ runs: same });
  await app.waitFor("id:support-difference >> text:No difference");
  await app.waitFor("id:support-difference >> text:/^With 24 people in each, a difference of up to \\d+ points may not show$/");
  await app.waitFor(`${comparison}text:/^−\\d+ to \\+\\d+$/ >> nth=0`);
}, 120_000);

test("a tie for the top choice is called one", async () => {
  const app = await openResults({ runs: same });
  const row = `role:button[Open ${same[0].name}]`;
  await app.waitFor(`${row} >> text:Tied`);
  expect(app.accessibility(row)!.description!).toContain("Top choice: Tied.");
}, 120_000);

test("the heads of the table have room for the widest system font, also with larger text", async () => {
  for (const fontScale of [1, 1.3]) {
    const app = await openResults({ runs: [week] }, { fontScale });
    await app.waitFor("text:Finished");
    for (const head of ["Support", "Change", "People", "Rounds", "Finished"]) {
      expect(app.layout(`role:table >> text:${head} >> nth=0`)!.width > textWidth(head, 11 * fontScale) * 1.2).toBe(true);
    }
  }
}, 120_000);

test("a row opens its simulation with the focus on its page", async () => {
  const app = await openResults({ runs: [week] });
  await openRun(app, week.name);
  await app.waitFor("id:open-support");
  // The first stops are texts that are cut, on which Return does nothing. From anywhere else, Return leaves the page.
  for (let step = 0; step < 3 && app.count("id:widget-detail") === 0; step++) {
    await app.keyboard.press("tab");
    await app.keyboard.press("enter");
    await app.waitFor("id:widget-detail", { timeout: 700 }).catch(() => {});
  }
  expect(app.count("id:widget-detail")).toBe(1);
}, 120_000);

/** More than a window has room for, by far. Every third has not run. */
const many: FakeRun[] = Array.from({ length: 300 }, (_, index) => ({
  name: `Variant ${index + 1}`, people: 4, rounds: 1, ...(index % 3 === 1 ? { status: "draft" } : {}),
}));
const rowsBuilt = (app: App): number => app.count("role:button[/^Open Variant/]");

test("a space of hundreds opens on its first, and builds the others only near the window", async () => {
  const app = await openResults({ runs: many });
  await app.waitFor("id:support-difference");
  expect(rowsBuilt(app)).toBe(20);
  await app.scroll("id:space-page", 600);
  await shootStill(app, "graph-space-many");
  // The first of the others takes the focus of the button, so Return opens it.
  await app.press("role:button[Show 280 more simulations]");
  await app.waitFor("role:button[Open Variant 21]");
  await app.keyboard.press("enter");
  await app.waitFor("role:header[Variant 21]");
  await app.press("role:treeitem[Harbour district]");
  await app.press("role:button[Show 280 more simulations]");
  await app.waitFor("role:button[Open Variant 21]");
  await app.waitFor("id:show-rest", { state: "gone" });
  expect(rowsBuilt(app) < 100).toBe(true);
  // Tab goes on to rows that were not there.
  expect(app.count("role:button[Open Variant 60]")).toBe(0);
  for (let step = 0; step < 60 && app.count("role:button[Open Variant 60]") === 0; step++) {
    await pressAndSee(app, "tab");
  }
  expect(app.count("role:button[Open Variant 60]")).toBe(1);
  expect(rowsBuilt(app) < 100).toBe(true);
  expect(app.accessibility("role:button[Open Variant 60]")!.description!).toMatch(/^Support .* 4 people, 1 round\. Finished \d+ \w+\.$/);
  await app.keyboard.press("enter");
  await app.waitFor("role:tabpanel");
  expect(app.shows("role:header[/^Variant ([3-6]\\d)$/]")).toBe(true);
}, 120_000);

test("the comparison asked for in a space of hundreds is at the top, with both sides marked in their lists", async () => {
  const app = await askToCompare(many);
  await app.waitUntil(() => isAtTop(app));
  await app.keyboard.press("enter");
  // The newest of the two hundred that finished, far down in the list.
  await app.waitUntil(() => app.accessibility("role:option[Variant 300]")?.selected === true);
  expect(app.count("role:option") < 100).toBe(true);
  expect(isAtTop(app)).toBe(true);
}, 120_000);

test("the description of a space can be changed and removed where it is read", async () => {
  const app = await openResults({ runs: [week] });
  const [about, field, save] = ["id:space-about", "id:space-description", "id:describe-space-action"];
  await app.waitFor("text:What happens if Harbour Street closes to cars.");
  const edit = async (item: string, text: string) => {
    await app.press("id:page-menu");
    await choose(app, `role:menuitem[${item}]`);
    await app.waitFor(field);
    await app.clear(field);
    if (text) await app.paste(field, { text });
  };
  await edit("Edit Description…", "Closing it. ".repeat(167).slice(0, 2001));
  await app.waitFor("text:Use at most 2,000 characters. This has 2,001.");
  expect(app.accessibility(save)?.disabled).toBe(true);
  await app.press("id:describe-space-cancel");
  await edit("Edit Description…", "Every way to close the street.");
  await app.press(save);
  await app.waitFor("text:Every way to close the street.");
  await edit("Edit Description…", "");
  await app.press(save);
  await app.waitFor(about, { state: "gone" });
  await edit("Add Description…", "Back again.");
  await app.press(save);
  await app.waitFor("text:Back again.");
}, 120_000);

test("a change that could be chance says so in the table", async () => {
  const app = await openResults({ runs: [{ name: "Hardly moved", people: 24, drift: 0.2 }, weekends] });
  await app.waitFor("text:May be chance");
  expect(app.accessibility("role:button[Open Hardly moved]")!.description!).toContain("since the first answers, may be chance.");
  expect(app.accessibility(`role:button[Open ${weekends.name}]`)!.description!).not.toContain("may be chance");
}, 120_000);

test("asked for from a simulation, the comparison has both sides, is at the top and has the focus", async () => {
  const runs: FakeRun[] = [week, ...Array.from({ length: 14 }, (_, index) => ({ name: `Variant ${index + 1}`, people: 12 }))];
  const app = await askToCompare(runs);
  await app.waitFor(`text:/in “${week.name}”.* in “Variant 14”/ >> nth=0`);
  await app.waitUntil(() => isAtTop(app));
  // The focus is on the second of the two, so Return opens its list.
  await app.keyboard.press("enter");
  await app.waitFor("role:option[Variant 1]");
  expect(app.accessibility(`role:option[${week.name}]`)?.disabled).toBe(true);
  // It stays there: the field that takes the focus must not scroll the page once more.
  expect(isAtTop(app)).toBe(true);
}, 120_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`pictures of two equal sides and of a space's description, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [...same, split] }, { colorScheme });
    await compare(app, same[0].name, same[1].name);
    await app.waitFor("id:support-difference >> text:No difference");
    await shootStill(app, `graph-space-equal-${colorScheme}`);
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Edit Description…]");
    await app.waitFor("id:space-description");
    await shoot(app, `graph-space-description-${colorScheme}`);
  }, 400_000);

  test(`pictures of a space and its comparison, ${colorScheme}`, async () => {
    const runs: FakeRun[] = [
      week, weekends,
      { name: "Close it with loading bays", status: "running", reached: 3 },
      { name: "Close it for one summer", status: "cancelled", reached: 4 },
      { name: "Close it with paid parking", status: "draft" },
      unusable,
      { name: "Two free buses", people: 24, drift: 0.7 },
    ];
    const app = await openResults({ runs }, { colorScheme });
    await app.waitFor("id:support-difference");
    await compare(app, week.name, unusable.name);
    await app.waitFor("id:comparison-unusable");
    await shoot(app, `graph-space-unusable-${colorScheme}`);
    await compare(app, week.name, weekends.name);
    await app.waitFor(`text:${clear}`);
    await shootStill(app, `graph-space-${colorScheme}`);
    await app.scroll("id:space-page", 520);
    await shootStill(app, `graph-compare-${colorScheme}`);
    await app.scroll("id:space-page", 900);
    await shootStill(app, `graph-compare-end-${colorScheme}`);
  }, 400_000);

  for (const size of [{ width: 880, height: 560 }, { width: 1600, height: 1000 }]) {
    test(`a space in a window of ${size.width} by ${size.height}, ${colorScheme}`, async () => {
      const app = await openResults({ runs: [week, weekends], size }, { colorScheme });
      await app.waitFor("id:support-difference");
      await shootStill(app, `graph-space-${size.width}-${colorScheme}`);
    }, 400_000);
  }
}
