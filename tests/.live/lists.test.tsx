/**
 * Holds `fake-library.ts` against the real core: the same changes, and the same answers about the lists and the app's own
 * runs. Run it as `core.test.tsx` says, with a folder of its own, while `node tests/.live/endpoint.mjs` plays the people
 * of its one run. It sends nothing to any other computer.
 */
import { expect, open, test } from "nsh/test";
import { shoot } from "../shoot";

test("the lists of the fakes change as the real core's do", async () => {
  const app = await open("./Lists.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.waitUntil(() => app.texts().length > 0, { timeout: 60_000 });
  // One line for each difference, then what the rows say of their results, then the sum.
  const lines = app.texts();
  expect(lines.filter((line) => line.startsWith("stopped: "))).toEqual([]);
  expect(lines.slice(0, -3)).toEqual([]);
  // Without `endpoint.mjs` the run fails.
  expect(lines.at(-3)).toContain('"said":"Top choice: Tied."');
  expect(lines.at(-2)).toBe("Unusable in the list: core false | fake false, true.");
  expect(lines.at(-1)).toMatch(/^\d+ steps compared, 0 differ\.$/);
}, 90_000);

test("a tie is called one in the table of a space", async () => {
  const app = await open("../../App.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.press("role:treeitem[Even]");
  await app.waitFor("role:button[Open Split] >> text:Tied");
  await shoot(app, "live-tied");
}, 60_000);
