import { open, type App, type OpenOptions } from "nsh/test";
import type { Setting } from "./FakeApp";

/** Opens the app on the fake core as `setting` describes. `entry` is the way from the test to `FakeApp.tsx`. */
export function openFake(entry: string, setting: Setting = {}, options: OpenOptions = {}): Promise<App> {
  const size = setting.size ?? { width: 1180, height: 780 };
  return open(entry, {
    platform: "linux",
    ...size,
    ...options,
    storage: { "test.setting": JSON.stringify({ size, ...setting }), ...options.storage },
  });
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
