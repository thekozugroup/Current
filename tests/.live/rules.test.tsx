/**
 * Holds the fake core of the tests against the real one: the same requests, and the same answers, sentences and
 * limits. When a rule of the engine changes, this fails and names what the fake still says. Run it as
 * `core.test.tsx` says, with a folder of its own. It sends nothing to any endpoint but a closed port of this
 * computer and `endpoint.mjs`, which has to run.
 */
import { expect, open, test } from "nsh/test";

test("the fake core answers as the real one does", async () => {
  const app = await open("./Rules.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.waitUntil(() => app.texts().length > 0, { timeout: 90_000 });
  // One line for each difference, then the sum.
  const lines = app.texts();
  expect(lines.slice(0, -1)).toEqual([]);
  expect(lines.at(-1)).toMatch(/^\d+ steps compared, 0 differ\.$/);
}, 120_000);
