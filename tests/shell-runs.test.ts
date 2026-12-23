/** What the shell does about runs: quitting while one goes on, and telling that one has ended. */
import { describe, expect, test, type App } from "nsh/test";
import { headless, onPlatform, openFake } from "./open-fake";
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
