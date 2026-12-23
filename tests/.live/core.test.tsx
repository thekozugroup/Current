/**
 * The interface on the real core. It writes to the core's data folder, so `nsh test` leaves this hidden
 * folder out, and each run names a folder of its own, which every app it opens shares:
 *
 *   CURRENT_DATA_DIR="$(mktemp -d)" nsh test tests/.live/core.test.tsx
 *   CURRENT_DATA_DIR="$(mktemp -d)" nsh test tests/.live/core.test.tsx --target linux --headless
 *
 * The second also takes pictures, as `.nsh/shot-*.png`. `ext/current-native/tests/bridge.rs` checks the Rust half
 * of the bridge on every `nsh test`.
 */
import { expect, open, test } from "nsh/test";
import { shoot } from "../shoot";

test("requests reach the core and errors come back whole", async () => {
  const app = await open("./Bridge.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.waitFor("text:finished", { timeout: 20_000 });
  for (const line of ["spaces 1", "simulations 1", "results ready", "missing not_found", "invalid invalid name"]) {
    expect(app.shows(`text:${line}`)).toBe(true);
  }
}, 60_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`the sample in ${colorScheme}`, async () => {
    const app = await open("../../App.tsx", { platform: "linux", width: 1180, height: 780, colorScheme });
    await app.waitFor("role:treeitem[Sample space]");
    await app.press("label:Expand Sample space");
    await app.press("role:treeitem >> nth=1");
    await shoot(app, `sample-${colorScheme}`);
  }, 60_000);
}
