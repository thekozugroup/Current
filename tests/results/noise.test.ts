/** When a change is said to be noise: one answer for a widget, its detail and the table of a space. */
import { expect, test } from "nsh/test";
import type { Decision } from "../../src/api/types";
import { sinceFirstMean } from "../../src/pages/simulation/words/decisions";
import { noiseText, sinceFirst, sinceFirstOnWidget } from "../../src/pages/simulation/words/reading";
import { isMoodNoise, isShareNoise } from "../../src/viz/noise";

test("a change is noise when the engine says so and it does not read as none", () => {
  expect(isShareNoise(0.12, false)).toBe(true);
  // −0.5 points are written as −1, and 0.4 as none.
  expect(isShareNoise(-0.005, false)).toBe(true);
  expect(isShareNoise(0.004, false)).toBe(false);
  expect(isShareNoise(0.12, true)).toBe(false);
  // The engine could not tell.
  expect(isShareNoise(0.12, null)).toBe(false);
  expect(isShareNoise(null, false)).toBe(false);
  expect(isMoodNoise({ mean: 0.12, baselineMean: 0.1, changeBeyondNoise: false })).toBe(true);
  expect(isMoodNoise({ mean: 0.101, baselineMean: 0.1, changeBeyondNoise: false })).toBe(false);
});

test("half a point down reads the same on a widget, in its detail and in a list", () => {
  expect(sinceFirstOnWidget(-0.005, false).note).toBe("Down 1 point, may be chance");
  expect(sinceFirst(-0.005, false)).toBe("Down 1 point since the first answers. This may be chance. People answer a little differently each time they are asked.");
  expect(noiseText([{ name: "Shops", change: -0.005, beyondNoise: false }, { name: "Residents", change: 0.2, beyondNoise: true }])).toBe("May be chance: Shops.");
  expect(sinceFirst(0.004, false)).toBe("No change since the first answers.");
});

test("a scale's change is one sentence, with room for both parts only in a detail", () => {
  const scale = (change: number | null, changeBeyondNoise: boolean | null) =>
    ({ kind: "scale", change, changeBeyondNoise, decimals: 1 }) as Extract<Decision, { kind: "scale" }>;
  const both = (change: number | null, beyondNoise: boolean | null) => [sinceFirstMean(scale(change, beyondNoise)), sinceFirstMean(scale(change, beyondNoise), "full")];
  expect(both(1.1, true)).toEqual(["+1.1 since the first answers", "+1.1 since the first answers"]);
  expect(both(1.1, false)).toEqual(["+1.1, may be chance", "+1.1 since the first answers, may be chance"]);
  expect(both(0.04, false)).toEqual(["No change since the first answers", "No change since the first answers"]);
  expect(both(null, null)).toEqual(["", ""]);
});
