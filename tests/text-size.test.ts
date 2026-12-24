/** The size of text on macOS, which does not tell the app the one chosen in its settings. */
import { expect, test, type App } from "nsh/test";
import { headless, onPlatform, openFake } from "./open-fake";
import { shootStill } from "./shoot";

const general = async (platform: "linux" | "macos", storage: Record<string, string> = {}): Promise<App> => {
  const app = await openFake("./FakeApp.tsx", { endpoints: 1, library: true }, { platform, storage });
  await app.press("role:button[Settings]");
  await app.press("role:tab[General]");
  return app;
};
const row = (app: App): number => app.layout("id:sidebar-new-simulation")!.height;

test("a system that tells its text size has no setting for it, and one that was kept changes nothing", async () => {
  const app = await general("linux", { "text.size": '"larger"' });
  expect(app.count("text:Text size")).toBe(0);
  expect(row(app)).toBe(28);
});

test("on macOS the app has a text size, at once and at the next launch", async () => {
  if (onPlatform()) return;
  const app = await general("macos");
  if (!headless(app)) return;
  expect(row(app)).toBe(28);
  await app.press("role:button[Larger]");
  await app.waitUntil(() => row(app) === 37);
  // The traffic lights stay centred at 22, so the icons beside them do as well. Here a point is one pixel, so half of one is rounded.
  const toggle = app.layout("role:button[Hide sidebar]")!;
  expect(Math.abs(toggle.y + toggle.height / 2 - 22) <= 0.5).toBe(true);
  const again = await general("macos", { "text.size": app.storage()["text.size"]! });
  await again.waitUntil(() => row(again) === 37);
  await again.press("role:button[Default]");
  await again.waitUntil(() => row(again) === 28);
});

for (const colorScheme of ["light", "dark"] as const) {
  // The pictures are taken on Linux.
  test(`the setting has a picture in ${colorScheme}`, async () => {
    const app = await openFake("./FakeApp.tsx", { endpoints: 1, library: true, tellsTextSize: false }, { colorScheme });
    await app.press("role:button[Settings]");
    await app.press("role:tab[General]");
    await app.press("role:button[Large]");
    await shootStill(app, `shell-text-size-${colorScheme}`);
  });
}
