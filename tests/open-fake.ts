import { open, type App, type OpenOptions } from "nsh/test";
import type { Setting } from "./FakeApp";

/** Whether an app that was opened before in this file ran on a platform. */
let drawn = false;
/**
 * Whether a test that only the headless app can take should end here. It is known from the first app of the file on,
 * so all but the first of these tests end before they open one, which takes seconds on a platform.
 */
export const onPlatform = (): boolean => drawn;

/** Opens the app on the fake core as `setting` describes. `entry` is the way from the test to `FakeApp.tsx`. */
export async function openFake(entry: string, setting: Setting = {}, options: OpenOptions = {}): Promise<App> {
  const size = setting.size ?? { width: 1180, height: 780 };
  const app = await open(entry, {
    platform: "linux",
    ...size,
    ...options,
    storage: { "test.setting": JSON.stringify({ size, ...setting }), ...options.storage },
  });
  drawn = !headless(app);
  return app;
}

/** Waits until every menu and list of options is gone. One that fades out is on screen for longer on a slower computer. */
export const popupsGone = (app: App): Promise<void> =>
  app.waitUntil(() => app.count("role:menu") + app.count("role:listbox") === 0);

/** Chooses an item of the open menu or list, and waits until that is gone. */
export async function choose(app: App, item: string): Promise<void> {
  await app.press(item);
  await popupsGone(app);
}

/** Whether the test drives the headless app. On a platform's own, closing the last window ends the run, and nothing can ask it to quit. */
export const headless = (app: App): boolean => {
  try {
    app.nativeProps("role:window");
    return true;
  } catch {
    return false;
  }
};
