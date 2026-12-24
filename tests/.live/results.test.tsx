/**
 * The results on the real core and its bundled sample, and the keyboard, which only a real platform moves
 * between views. See `core.test.tsx` for how to run it: with `--target`, in a data folder of its own.
 */
import { expect, open, test, type App } from "nsh/test";
import { TOOLTIP_WAIT } from "../results/open-results";
import { shoot, shootStill, still } from "../shoot";

async function openSample(colorScheme: "light" | "dark"): Promise<App> {
  const app = await open("../../App.tsx", { platform: "linux", width: 1180, height: 780, colorScheme });
  const button = "role:button[Load sample space]";
  const row = "role:treeitem[Sample space]";
  await app.waitUntil(() => app.shows(button) || app.shows(row));
  if (app.shows(button)) await app.press(button);
  await app.waitFor(row);
  await app.press(row);
  await app.press("role:button[/^Open /] >> nth=0");
  await app.waitFor("id:opinion-chart");
  return app;
}
/** How long a key may take to show. One that changes nothing on screen, as a stop without a ring, takes all of it. */
const KEY_SHOWS = 500;
/**
 * Presses a key and waits until the window looks otherwise. A platform moves the focus on its own time, and a test cannot
 * ask it where the focus is, but its ring shows.
 */
async function pressAndSee(app: App, key: string): Promise<void> {
  const look = async () => (await app.screenshot()).join();
  const before = await look();
  await app.keyboard.press(key);
  const end = Date.now() + KEY_SHOWS;
  while (Date.now() < end && (await look()) === before) await app.wait(10);
}
const pointOf = (app: App) => app.accessibility("id:frame-name")?.name;

test("the sample grades nothing, leaves nobody out, and its leading answers and themes are read without the pointer", async () => {
  const app = await openSample("light");
  await app.waitFor("id:left-out-widgets >> text:Not shown: Checks and Run details (example data)");
  await app.waitFor("id:open-agreement >> text:/agreement$|views$|^Divided$/");
  expect(app.count("text:/left out|unclear|no reply/")).toBe(0);
  expect(app.count("id:open-themes >> text:/^and \\d+ more$/")).toBe(0);
  const readable = [
    "id:open-report >> text:/^Support recovered/",
    "id:open-decisions-all >> text:Someone standing by to help at the machines",
    ...[0, 1, 2].map((nth) => `id:open-themes >> text:/^[A-Z].{8,}/ >> nth=${nth}`),
  ];
  for (const selector of readable) {
    await app.hover(selector);
    const name = app.accessibility(selector)!.name!;
    const shown = app.texts().filter((text) => text === name).length;
    // A tooltip with the whole text would show it once more.
    await app.wait(TOOLTIP_WAIT);
    expect(`${name}: ${app.texts().filter((text) => text === name).length - shown} tooltips`).toBe(`${name}: 0 tooltips`);
  }
}, 60_000);

for (const colorScheme of ["light", "dark"] as const) {
  for (const size of [{ width: 880, height: 1660 }, { width: 1600, height: 1100 }]) {
    test(`the sample at ${size.width}, ${colorScheme}`, async () => {
      const app = await openSample(colorScheme);
      await app.setViewport(size.width, size.height);
      await app.waitFor("id:open-posts >> text:/: most (replies|agreement|disagreement), \\d+$/");
      await shootStill(app, `results-dash-sample-${size.width}-${colorScheme}`);
    }, 60_000);
  }

  test(`every widget of the sample, ${colorScheme}`, async () => {
    const app = await openSample(colorScheme);
    await shoot(app, `results-dash-sample-${colorScheme}-1`);
    const widgets = [
      "support", "sentiment", "agreement", "changed", "opinion", "decisions-all", "themes", "tone",
      "segments", "voices", "report", "posts", "activity",
    ];
    for (const widget of widgets) expect(app.count(`id:widget-${widget}`)).toBe(1);
    await app.waitFor("id:open-support >> text:16 of 28");
    await app.waitFor("id:open-posts >> text:/: most (replies|agreement|disagreement), \\d+$/");
    await app.scroll("id:overview", 1200);
    await shootStill(app, `results-dash-sample-${colorScheme}-2`);
    await app.scroll("id:overview", -4000);
    for (const widget of widgets) {
      await app.press(`id:open-${widget}`);
      await app.waitFor("id:widget-detail");
      const explained = !["segments", "activity", "report"].includes(widget);
      expect(app.count("id:widget-detail >> role:button[How this is measured]")).toBe(explained ? 1 : 0);
      await shootStill(app, `results-dash-detail-${widget}-${colorScheme}`);
      await app.press("role:button[Done]");
      await app.waitFor("id:widget-detail", { state: "gone" });
    }
    await app.press("role:tab[Simulation]");
    await app.waitFor("id:scrubber");
    await app.waitFor("id:inputs-outputs >> text:/^28 people in /");
    await shootStill(app, `results-sample-${colorScheme}-graph`);
    // The first answers, six rounds and the final poll.
    expect(app.count("id:frame-7")).toBe(1);
    expect(app.count("id:frame-8")).toBe(0);
    await app.press("id:frame-0");
    await app.waitFor("text:28 posts, first answers");
    await app.press("text:People");
    await app.press("role:button[/, support$/] >> nth=0");
    await app.waitFor("id:person-details >> text:View over time");
    await shoot(app, `results-sample-${colorScheme}-person`);
  }, 120_000);
}

test("the arrow keys choose people in the graph and move through the run", async () => {
  const app = await openSample("light");
  await app.press("role:tab[Simulation]");
  await app.waitFor("id:scrubber");
  await app.press("id:frame-3");
  await app.waitUntil(() => pointOf(app) === "Round 3");
  // The graph comes before the list, and the scrubber is last. A wash of arrow keys on the way harms nothing.
  const tabUntil = async (reached: () => boolean) => {
    for (let step = 0; step < 60 && !reached(); step++) {
      await pressAndSee(app, "tab");
      await app.keyboard.press("right");
      await still(app);
    }
    expect(reached()).toBe(true);
  };
  await tabUntil(() => app.shows("id:person-details"));
  await app.keyboard.press("escape");
  await app.waitFor("id:person-details", { state: "gone" });
  await tabUntil(() => pointOf(app) === "Round 4");
  await app.keyboard.press("home");
  await app.waitUntil(() => pointOf(app) === "First answers");
}, 120_000);

test("the widgets are arranged with the keyboard alone", async () => {
  const app = await openSample("light");
  const press = async (key: string, times = 1) => {
    for (let time = 0; time < times; time++) {
      await pressAndSee(app, key);
    }
  };
  const kept = () => app.storage()["dashboard.layout"] ?? "";

  // The row that opened the page is gone, so GTK goes to the first widget's menu and then to the widget.
  await press("tab", 2);
  await shoot(app, "results-dash-focus");
  await press("enter");
  await app.waitFor("id:widget-detail");
  await still(app);
  await press("enter");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await press("enter");
  await app.waitFor("id:widget-detail");
  await press("escape");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await still(app);

  await press("shift+tab");
  await press("enter");
  await app.waitFor("text:Move Later");
  await press("down", 2);
  await press("enter");
  await app.waitUntil(() => /"support".*"report"/.test(kept()));

  await press("enter");
  await app.waitFor("text:Edit Widgets");
  await press("down", 5);
  await press("enter");
  await app.waitFor("id:widget-gallery");
  await still(app);
  // Editing begins on Done, and the first widget comes after it.
  await press("tab");
  await press("enter");
  await app.waitFor("id:widget-support", { state: "gone" });
  await press("mod+z");
  await app.waitFor("id:widget-support");
  await press("shift+mod+z");
  await app.waitFor("id:widget-support", { state: "gone" });
  // The focus goes to the first widget that can be added, so Return adds it.
  await app.press("id:show-gallery");
  await shootStill(app, "results-dash-gallery-focus");
  await press("enter");
  await app.waitFor("id:widget-support");
  await press("escape");
  await app.waitFor("id:widget-gallery", { state: "gone" });
}, 120_000);
