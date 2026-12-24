/** One way to round what the app shows: a half goes away from zero, as in the engine's export and the MCP server. */
import { expect, test } from "nsh/test";
import { intervalText } from "../src/viz/format";
import { changeText, decimal, exact, exactPercent, inPoints, percent, plain, roundHalfAway, signed, signedPoints } from "../src/ui/numbers";

test("the half of a share goes up, and the half of a fall goes down", () => {
  expect([0.125, 0.375, 0.625].map(percent)).toEqual(["13%", "38%", "63%"]);
  expect([0.125, 0.375, 0.625, -0.125].map(inPoints)).toEqual([13, 38, 63, -13]);
  expect([0.125, 0.375, 0.625, -0.125].map(signedPoints)).toEqual(["+13", "+38", "+63", "−13"]);
  expect([-0.125, -0.005, 0.005, -0.004].map(changeText)).toEqual(["−13 points", "−1 point", "+1 point", "No change"]);
  expect(intervalText({ count: 1, total: 8, share: 0.125, low: 0.125, high: 0.625 })).toBe("95% interval 13–63%");
});

test("a half that comes out a hair short is still a half", () => {
  // 23 of 40 is 57.5%, but 23 / 40 * 100 is 57.49999….
  expect([percent(23 / 40), signedPoints(23 / 40), signedPoints(-23 / 40)]).toEqual(["58%", "+58", "−58"]);
  const wrong: string[] = [];
  for (let total = 1; total <= 200; total += 1) {
    for (let count = 0; count <= total; count += 1) {
      const right = Math.floor((200 * count + total) / (2 * total));
      if (inPoints(count / total) !== right || inPoints(-count / total) !== (right === 0 ? 0 : -right)) wrong.push(`${count}/${total}`);
    }
  }
  expect(wrong).toEqual([]);
});

test("numbers with decimals round the same way, and what rounds to zero has no sign", () => {
  expect([0.125, 0.375, 0.625, -0.125].map((score) => signed(score))).toEqual(["+0.13", "+0.38", "+0.63", "−0.13"]);
  expect([0.125, 0.145].map((score) => [decimal(score, 2), signed(score)])).toEqual([["0.13", "+0.13"], ["0.15", "+0.15"]]);
  expect([0.1225, 0.335, 0.125].map(exactPercent)).toEqual(["12.3%", "33.5%", "12.5%"]);
  expect([plain(0.25), plain(-0.25), plain(-0.01), exact(0.0625)]).toEqual(["0.3", "−0.3", "0", "0.063"]);
  expect([12.5, -12.5, -0.2].map(roundHalfAway)).toEqual([13, -13, 0]);
});
