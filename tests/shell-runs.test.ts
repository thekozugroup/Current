/** What the shell does about runs: quitting while one goes on, and telling that one has ended. */
import { describe, expect, test, type App } from "nsh/test";
import { choose, headless, onPlatform, openFake } from "./open-fake";
import { endNotSaved } from "./results/engine-sentences";
import type { Setting } from "./FakeApp";
import { shoot, shootStill } from "./shoot";

const GOING = "Remove the free tier";
const row = (name: string): string => `role:treeitem[${name}]`;

async function library(setting: Setting = {}, storage: Record<string, string> = {}): Promise<App> {
  const app = await openFake("./FakeApp.tsx", { endpoints: 1, library: true, ...setting }, { storage });
  await app.waitFor(row("Pricing changes"));
  await app.press("label:Expand Pricing changes");
  await app.press("label:Expand City transit");
  return app;
}
const asked = (app: App, route: string): number => JSON.parse(app.storage()["test.asked"] ?? "{}")[route] ?? 0;
const told = (app: App): { id: string; title: string; body: string }[] => JSON.parse(app.storage()["test.notifications"] ?? "[]");

describe("quitting while a simulation runs", () => {
  test("asks first, and staying changes nothing", async () => {
    if (onPlatform()) return;
    const app = await library();
    if (!headless(app)) return;
    await app.quitRequest();
    await app.waitFor(`text:“${GOING}” is still running`);
    await app.keyboard.press("enter");
    await app.waitFor("role:alertdialog", { state: "gone" });
    expect(asked(app, "simulations/cancel")).toBe(0);
    expect(app.shows("label:Round 4 of 8")).toBe(true);
  });

  test("stops the run, then quits", async () => {
    if (onPlatform()) return;
    const app = await library();
    if (!headless(app)) return;
    await app.quitRequest();
    await app.press("role:button[Stop and quit]");
    await app.waitUntil(() => asked(app, "simulations/cancel") === 1);
  });

  test("asks before the window closes too", async () => {
    const app = await library();
    await app.window("main").pressClose();
    await app.waitFor("role:button[Stop and quit]");
    await app.press("role:button[Keep running]");
    expect(app.window("main").state()).toBeTruthy();
  });

  test("counts the runs when several go on", async () => {
    if (onPlatform()) return;
    const app = await library();
    if (!headless(app)) return;
    await app.press(row("Contactless fares only"));
    await app.keyboard.press("mod+r");
    await app.press("role:button[Delete and run]");
    await app.waitUntil(() => app.count("label:Stopped") === 0);
    await app.quitRequest();
    await app.waitFor("text:2 simulations are still running");
    expect(app.shows("text:Quitting stops them. What was collected is kept.")).toBe(true);
    await app.press("role:button[Stop and quit]");
    await app.waitUntil(() => asked(app, "simulations/cancel") === 2);
  });

  test("asks nothing about a run of the MCP server, which goes on without the app", async () => {
    if (onPlatform()) return;
    const app = await library({ runs: { elsewhere: [GOING] } });
    if (!headless(app)) return;
    await app.press(row("Contactless fares only"));
    await app.keyboard.press("mod+r");
    await app.press("role:button[Delete and run]");
    await app.waitUntil(() => app.count("label:Stopped") === 0);
    await app.quitRequest();
    await app.waitFor("text:“Contactless fares only” is still running");
    await app.press("id:quit-cancel");
    await app.keyboard.press("mod+.");
    await app.press("id:stop-run-action");
    await app.waitUntil(() => app.count("label:Stopped") === 1);
    await app.quitRequest();
    expect(app.count("role:alertdialog")).toBe(0);
  });

  for (const colorScheme of ["light", "dark"] as const) {
    test(`says when a run does not stop in time, with a picture in ${colorScheme}`, async () => {
      const setting: Setting = { endpoints: 1, library: true, runs: { stuck: [GOING] } };
      const app = await openFake("./FakeApp.tsx", setting, { colorScheme });
      await app.waitFor(row("Pricing changes"));
      await app.window("main").pressClose();
      await app.press("id:quit-action");
      await app.waitFor(`text:“${GOING}” is still stopping`);
      expect(app.shows("text:Quitting now may lose the last answers.")).toBe(true);
      await shootStill(app, `shell-quitting-late-${colorScheme}`);
      await app.press("id:quit-cancel");
      await app.waitFor("role:alertdialog", { state: "gone" });
    });
  }

  test("asks nothing once no run is left", async () => {
    if (onPlatform()) return;
    const app = await library();
    if (!headless(app)) return;
    await app.press(row(GOING));
    await app.keyboard.press("mod+.");
    await app.press("id:stop-run-action");
    await app.waitUntil(() => app.count("label:Stopped") === 2);
    await app.quitRequest();
    expect(app.count("role:alertdialog")).toBe(0);
  });

  for (const colorScheme of ["light", "dark"] as const) {
    test(`has a picture in ${colorScheme}`, async () => {
      const app = await openFake("./FakeApp.tsx", { endpoints: 1, library: true }, { colorScheme });
      await app.waitFor(row("Pricing changes"));
      await app.window("main").pressClose();
      await app.waitFor("role:alertdialog");
      await shootStill(app, `shell-quitting-${colorScheme}`);
    });
  }
});

describe("a run that ends", () => {
  const ticks = "label:/^Round \\d of 8$/";
  for (const colorScheme of ["light", "dark"] as const) {
    test(`has a dot where its ticks were, with pictures in ${colorScheme}`, async () => {
      const setting: Setting = { endpoints: 1, library: true, ending: { at: 5, status: "completed" } };
      const app = await openFake("./FakeApp.tsx", setting, { colorScheme });
      await app.waitFor(row("Pricing changes"));
      await app.press("label:Expand Pricing changes");
      await app.waitFor(ticks);
      expect(app.count("label:New results")).toBe(0);
      await shoot(app, `shell-row-running-${colorScheme}`);
      await app.waitFor("label:New results", { timeout: 20_000 });
      expect(app.count(ticks)).toBe(0);
      await shootStill(app, `shell-row-ended-${colorScheme}`);
    }, 60_000);
  }

  test("marks its row until its page is opened", async () => {
    const app = await library({ ending: { at: 4, status: "completed" } });
    await app.waitFor("label:New results", { timeout: 20_000 });
    await app.press(row(GOING));
    await app.waitFor("label:New results", { state: "gone" });
    // On a platform the window of a test may not be the one in front.
    if (headless(app)) expect(told(app)).toEqual([]);
  }, 60_000);

  test("says that it failed", async () => {
    const app = await library({ ending: { at: 4, status: "failed" } });
    await app.waitFor("label:Failed, not opened yet", { timeout: 20_000 });
  }, 60_000);

  for (const [status, words] of [["completed", "is finished"], ["failed", "has failed"]] as const) {
    test(`is said once wherever the person is when it ${status}`, async () => {
      const app = await library({ ending: { at: 5, status } });
      const said = `text:The run of “${GOING}” ${words}`;
      await app.press(row(GOING));
      await app.press("role:tab[Simulation]");
      expect(app.count(said)).toBe(0);
      await app.waitFor(said, { timeout: 20_000 });
      expect(app.count(said)).toBe(1);
    }, 60_000);
  }

  test("is said by its own Overview alone", async () => {
    const app = await library({ ending: { at: 5, status: "completed" } });
    await app.press(row(GOING));
    await app.waitUntil(() => app.count("label:Round 4 of 8") === 0, { timeout: 20_000 });
    expect(app.count("text:/^The run of/")).toBe(0);
  }, 60_000);

  test("is no news on its own page", async () => {
    const app = await library({ ending: { at: 5, status: "completed" } });
    await app.press(row(GOING));
    await app.waitUntil(() => app.count("label:Round 4 of 8") === 0, { timeout: 20_000 });
    expect(app.count("label:New results")).toBe(0);
  }, 60_000);

  test("sends a notification while the app is in the background", async () => {
    if (onPlatform()) return;
    const app = await openFake("./FakeApp.tsx", { library: true, ending: { at: 6, status: "completed" } }, { clock: {} });
    if (!headless(app) || !app.clock) return;
    await app.waitUntil(() => app.storage()["test.notifications.asked"] === "true");
    await app.setLifecycle("background");
    await app.clock.runFor(60_000);
    expect(told(app).map(({ title, body }) => [title, body])).toEqual([[GOING, "The run is finished."]]);
  });
});

const REASON = endNotSaved;
/** One run is over and cannot be saved, also not while the app quits. */
const UNSAVED: Setting = { instead: { running: { endUnsaved: true, error: REASON } }, runs: { stuck: [GOING] } };
const FAILS = "text:If you quit now, it counts as failed. Its answers are kept.";
/** The kit's mark, in place of the progress of a run. */
const MARK = `label:${REASON}`;

describe("a run that is over while its end is not saved", () => {
  const over = "id:end-not-saved";

  test("is not called running on the way out, and is asked about once", async () => {
    if (onPlatform()) return;
    const app = await library(UNSAVED);
    if (!headless(app)) return;
    await app.quitRequest();
    await app.waitFor(`text:“${GOING}” is not saved yet`);
    expect(app.shows(FAILS)).toBe(true);
    await app.press("role:button[Stay]");
    await app.waitFor("role:alertdialog", { state: "gone" });
    await app.quitRequest();
    await app.press("role:button[Quit anyway]");
    await app.waitFor("role:alertdialog", { state: "gone" });
  });

  test("is told from a run that still goes on", async () => {
    if (onPlatform()) return;
    const app = await library({ ...UNSAVED, insteadOf: GOING });
    if (!headless(app)) return;
    await app.press(row("Contactless fares only"));
    await app.keyboard.press("mod+r");
    await app.press("role:button[Delete and run]");
    await app.waitUntil(() => app.count("label:Stopped") === 0);
    await app.quitRequest();
    await app.waitFor("text:“Contactless fares only” is still running");
    expect(app.shows(`text:Quitting stops it and keeps what was collected. “${GOING}” is over but not saved yet, and counts as failed if you quit.`)).toBe(true);
    await app.press("role:button[Stop and quit]");
    await app.waitFor("role:alertdialog", { state: "gone" });
    expect(asked(app, "simulations/cancel")).toBe(1);
  });

  test("is not said to stop when it is deleted", async () => {
    const app = await library(UNSAVED);
    await app.press(row(GOING));
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Delete…]");
    await app.waitFor("text:Its setup and results are deleted. This cannot be undone.");
  });

  test("has a mark instead of its progress, in the sidebar and in its space", async () => {
    const app = await library(UNSAVED);
    expect(app.count(MARK)).toBe(1);
    expect(app.count("label:Round 4 of 8")).toBe(0);
    await app.press(row("Pricing changes"));
    await app.waitFor(`role:button[Open ${GOING}]`);
    expect(app.count("role:image[Not saved yet]")).toBe(1);
    // The cell has the short form, as the other rows do. The whole sentence is on the run's own page.
    await app.waitFor(`role:button[Open ${GOING}] >> text:Not saved yet`);
    expect(app.count(`role:button[Open ${GOING}] >> text:/could not be saved/`)).toBe(0);
    expect(app.accessibility(`role:button[Open ${GOING}]`)!.description!.startsWith("Not saved yet. ")).toBe(true);
    expect(app.count("role:progressbar")).toBe(0);
  });

  for (const colorScheme of ["light", "dark"] as const) {
    test(`has pictures in ${colorScheme}`, async () => {
      const app = await openFake("./FakeApp.tsx", { endpoints: 1, library: true, ...UNSAVED }, { colorScheme });
      await app.press(row("Pricing changes"));
      await app.waitFor(MARK);
      await shootStill(app, `shell-unsaved-space-${colorScheme}`);
      await app.press(row(GOING));
      await app.press("id:page-menu");
      await choose(app, "role:menuitem[Delete…]");
      await app.waitFor("role:alertdialog");
      await shootStill(app, `shell-unsaved-delete-${colorScheme}`);
      await app.keyboard.press("escape");
      await app.waitFor("role:alertdialog", { state: "gone" });
      await app.window("main").pressClose();
      await app.waitFor(FAILS);
      await shootStill(app, `shell-unsaved-quitting-${colorScheme}`);
    }, 90_000);
  }

  test("says so on its page as soon as it happens, and can no longer be stopped", async () => {
    const app = await library({ instead: { running: { endUnsaved: true, error: REASON } }, insteadFrom: 1 });
    await app.press(row(GOING));
    await app.waitFor("role:button[Stop]");
    expect(app.count(over)).toBe(0);
    await app.waitFor(`${over} >> text:${REASON}`);
    await app.waitFor("role:button[Stop]", { state: "gone" });
  }, 60_000);

  // The core always gives a reason. Without one it shows that the state is read, not guessed from the reason.
  test("is told by its own field, not by the reason", async () => {
    const app = await library({ instead: { running: { endUnsaved: true } } });
    await app.press(row(GOING));
    await app.waitFor(over);
    expect(app.count("role:button[Stop]")).toBe(0);
    await app.keyboard.press("mod+.");
    expect(app.count("role:alertdialog")).toBe(0);
  });
});
