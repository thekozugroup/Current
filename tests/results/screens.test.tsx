/** The pages of a simulation in each of their states, with a picture of each: `nsh test --target linux`. */
import { expect, test, type App } from "nsh/test";
import { shoot, shootStill, still } from "../shoot";
import type { FakeRun } from "./fake-results";
import { atPoint, openResults, openRun, windowOf } from "./open-results";
import { choose } from "../open-fake";

const schemes = ["light", "dark"] as const;
const full: FakeRun = { name: "Close the street all week" };
/** Pictures of the whole Overview, a window's height at a time. */
async function shootOverview(app: App, name: string, screens: number, step: number): Promise<void> {
  await shoot(app, `results-${name}-1`);
  for (let screen = 2; screen <= screens; screen++) {
    await app.scroll("id:overview", step);
    await shootStill(app, `results-${name}-${screen}`);
  }
}

for (const colorScheme of schemes) {
  test(`Overview of a finished run, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [full] }, { colorScheme });
    await openRun(app, full.name);
    await app.waitFor("id:widget-grid");
    await still(app);
    await shootOverview(app, `dash-${colorScheme}`, 2, 620);
  }, 400_000);

  test(`Overview of runs that are not complete, ${colorScheme}`, async () => {
    const runs: FakeRun[] = [
      { name: "Early", status: "running", reached: -1, phase: "baseline" },
      { name: "Halfway", status: "running", reached: 3 },
      { name: "Broken off", status: "failed", reached: 2 },
      { name: "Never answered", status: "failed", reached: -1, phase: "preparing" },
      { name: "Stopped", status: "cancelled", reached: 4 },
    ];
    const texts: Record<string, string> = {
      Early: "Numbers appear after the first answers.",
      Halfway: "The numbers are partial until the run finishes.",
      "Broken off": "This run failed",
      "Never answered": "This run failed",
      Stopped: "Stopped after round 4 of 6 >> nth=0",
    };
    const app = await openResults({ runs }, { colorScheme });
    for (const { name } of runs) {
      await openRun(app, name);
      await app.waitFor(`text:${texts[name]}`);
      const shot = `dash-${name.toLowerCase().replaceAll(" ", "-")}-${colorScheme}`;
      if (name !== "Never answered") await shootOverview(app, shot, 2, 620);
      else await shoot(app, `results-${shot}`);
      await app.press("role:treeitem[Harbour district]");
    }
  }, 400_000);

  test(`Overview with nothing to discuss, no outcomes, and as much as there can be, ${colorScheme}`, async () => {
    const runs: FakeRun[] = [
      { name: "Survey", rounds: 0 },
      { name: "Statement only", outcomes: 0, segments: 0 },
      { name: "Everything at once", outcomes: 8, segments: 12, people: 120, rounds: 10 },
      { name: "Without analysis", analysis: false },
      { name: "Nobody answered", silent: true },
    ];
    const app = await openResults({ runs }, { colorScheme });
    await openRun(app, "Survey");
    await app.waitFor("id:open-opinion >> text:/^No discussion\\./");
    await shootOverview(app, `dash-no-rounds-${colorScheme}`, 2, 620);
    await app.press("role:treeitem[Harbour district]");
    await openRun(app, "Statement only");
    await app.waitFor("text:No outcomes in this simulation");
    await app.waitFor("text:No segments in this simulation");
    await shootOverview(app, `dash-no-outcomes-${colorScheme}`, 2, 620);
    await app.press("role:treeitem[Harbour district]");
    await openRun(app, "Without analysis");
    await app.waitFor("id:open-themes >> text:/returned no usable themes$/");
    await shootOverview(app, `dash-no-analysis-${colorScheme}`, 2, 620);
    await app.press("role:treeitem[Harbour district]");
    await openRun(app, "Nobody answered");
    for (const widget of ["support", "agreement", "changed", "opinion", "segments"]) {
      await app.waitFor(`id:open-${widget} >> text:/^Nobody gave (a|two) clear/`);
    }
    for (const widget of ["sentiment", "tone"]) await app.waitFor(`id:open-${widget} >> text:Nobody said how they feel`);
    await shootOverview(app, `dash-nobody-answered-${colorScheme}`, 2, 620);
    await app.press("role:treeitem[Harbour district]");
    await openRun(app, "Everything at once");
    await app.waitFor("id:open-segments");
    await shootOverview(app, `dash-everything-${colorScheme}`, 2, 640);
    await app.press("role:tab[Simulation]");
    await app.waitFor("id:scrubber");
    await shoot(app, `results-graph-everything-${colorScheme}`);
  }, 400_000);

  test(`Unsaved changes to a draft that was run somewhere else, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [{ name: "Shared draft", status: "draft", elsewhere: "completed" }] }, { colorScheme });
    await app.press("role:treeitem[Shared draft]");
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " And at night?");
    await app.wait(10_000);
    await app.waitFor("id:ran-elsewhere");
    await shootStill(app, `results-ran-elsewhere-${colorScheme}`);
    await app.press("role:button[Save draft]");
    await app.waitFor("role:alertdialog >> role:button[Save as copy]");
    await shootStill(app, `results-ran-elsewhere-saving-${colorScheme}`);
  }, 400_000);

  test(`Simulation tab through a run, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [full] }, { colorScheme });
    await openRun(app, full.name, "Simulation");
    await app.waitFor("id:scrubber");
    await shoot(app, `results-graph-final-${colorScheme}`);
    await app.press("id:frame-0");
    await atPoint(app, "First answers");
    await shoot(app, `results-graph-first-answers-${colorScheme}`);
    await app.press("id:frame-3");
    await atPoint(app, "Round 3");
    await shoot(app, `results-graph-round-3-${colorScheme}`);
    await app.press("id:toggle-inputs");
    await shootStill(app, `results-graph-collapsed-${colorScheme}`);
    await app.press("text:People");
    await shootStill(app, `results-graph-people-${colorScheme}`);
    await app.press("role:button[/^Bram Berg, /]");
    await app.waitFor("id:person-details >> role:header[Bram Berg]");
    await shoot(app, `results-graph-person-${colorScheme}`);
    await app.press("role:button[Close]");
    await app.press("role:tab[Overview]");
    await app.press("id:open-themes");
    await app.press("role:button[/^Show \\d+ posts$/] >> nth=0");
    await app.waitFor("id:posts-caption");
    await shootStill(app, `results-graph-theme-${colorScheme}`);
    await app.press("id:export-menu");
    await app.waitFor("role:menuitem[Report as Markdown…]");
    await shoot(app, `results-export-menu-${colorScheme}`);
  }, 400_000);

  test(`Simulation tab before there is anything, during a run, and with many people, ${colorScheme}`, async () => {
    const runs: FakeRun[] = [
      { name: "Starting", status: "running", reached: -1, phase: "preparing" },
      { name: "Asking", status: "running", reached: -1, phase: "baseline" },
      { name: "Halfway", status: "running", reached: 3 },
      { name: "Crowd", people: 200, segments: 5 },
    ];
    const app = await openResults({ runs }, { colorScheme });
    await openRun(app, "Starting", "Simulation");
    await app.waitFor("text:The graph appears when the people are created.");
    await shoot(app, `results-graph-empty-${colorScheme}`);
    for (const name of ["Asking", "Halfway", "Crowd"]) {
      await app.press("role:treeitem[Harbour district]");
      await openRun(app, name, "Simulation");
      await app.waitFor("id:agent-graph");
      await shootStill(app, `results-graph-${name.toLowerCase()}-${colorScheme}`);
    }
  }, 400_000);

  test(`Space page and comparison, ${colorScheme}`, async () => {
    const runs: FakeRun[] = [
      { name: "Close the street all week", people: 100, drift: -0.5 },
      { name: "Close the street at weekends", people: 100, drift: 0.8 },
      { name: "Close it with loading bays", status: "running", reached: 3 },
      { name: "Close it at night", status: "failed", reached: 2 },
      { name: "Close it for one summer", status: "cancelled", reached: 4 },
      { name: "Close it with paid parking", status: "draft" },
      { name: "Two free buses", people: 24, drift: 0.7 },
    ];
    const app = await openResults({ runs }, { colorScheme });
    await app.waitFor("text:The difference could be chance");
    await shoot(app, `results-space-unclear-${colorScheme}`);
    await app.press("id:compare-a");
    await choose(app, "role:option[Close the street all week]");
    await app.press("id:compare-b");
    await choose(app, "role:option[Close the street at weekends]");
    await app.waitFor("text:Larger than chance alone would usually give");
    await shootStill(app, `results-space-clear-${colorScheme}`);
    await app.scroll("id:space-page", 600);
    await shootStill(app, `results-space-clear-${colorScheme}-2`);
  }, 400_000);

  for (const size of [{ width: 880, height: 560 }, { width: 1600, height: 1000 }]) {
    test(`A window of ${size.width} by ${size.height}, ${colorScheme}`, async () => {
      const app = await openResults({ runs: [full, { name: "At weekends" }], size }, { colorScheme });
      const shot = `${size.width}-${colorScheme}`;
      await shoot(app, `results-space-${shot}`);
      await openRun(app, full.name);
      await app.waitFor("id:widget-grid");
      await still(app);
      // The large window holds the whole default, down to the button under it.
      if (size.width > 1000) {
        const real = windowOf(app, "id:overview");
        // Some desktops draw a border of a point inside the window.
        const whole = size.width - real.width <= 2 && size.height - real.height <= 2;
        // Only a Mac holds a window to its screen, and has its buttons before the sidebar's. Elsewhere a smaller one is a mistake.
        const isMac = app.layout("role:button[Hide sidebar]")!.x > 40;
        if (!isMac) expect(whole).toBe(true);
        if (whole) {
          const { y, height } = app.layout("id:edit-widgets")!;
          expect(y + height <= real.height).toBe(true);
        } else {
          console.warn(`The screen holds a window of ${real.width} by ${real.height}, so whether the default fits ${size.width} by ${size.height} was not checked.`);
        }
      }
      await shootOverview(app, `dash-${shot}`, size.width < 1000 ? 3 : 1, size.height - 140);
      await app.press("role:tab[Simulation]");
      await app.waitFor("id:scrubber");
      await shoot(app, `results-graph-${shot}`);
    }, 400_000);
  }
}
