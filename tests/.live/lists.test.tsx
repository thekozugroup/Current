/**
 * Holds `fake-library.ts` against the real core: the same changes, and the same answers about the lists and the app's own
 * runs. Run it as `core.test.tsx` says, with a folder of its own. It sends nothing to any endpoint but a closed port of
 * this computer.
 */
import { expect, open, test } from "nsh/test";

test("the lists of the fakes change as the real core's do", async () => {
  const app = await open("./Lists.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.waitUntil(() => app.texts().length > 0, { timeout: 60_000 });
  // One line for each difference, then what the rows say of their results, then the sum.
  const lines = app.texts();
  expect(lines.slice(0, -2)).toEqual([]);
  expect(lines.at(-2)).toBe("Unusable in the list: core false | fake false, true.");
  expect(lines.at(-1)).toMatch(/^\d+ steps compared, 0 differ\.$/);
}, 90_000);
