import { expect, test } from "nsh/test";
import type { Bands, GraphNode, Share, SimulationSummary } from "../../src/api/types";
import { outcomeLine } from "../../src/pages/simulation/graph/InputsOutputs";
import { latestPair } from "../../src/pages/space/Compare";
import { bandCenters, nearest, spreadLabels, stretches } from "../../src/viz/chart-geometry";
import {
  bandOf, changeText, counted, dayText, duration, intervalText, percent, plain, scaleRange, shareText, signed, signedPoints,
} from "../../src/viz/format";
import { fitted, frameOf, neighbour, nodeAt, onCanvas, placeNames, shortName, zoomAround } from "../../src/viz/graph-geometry";

const share = (count: number, total: number, low = 0, high = 1): Share => ({ count, total, share: count / total, low, high });

test("a stance is in the band the engine puts it in, limits included", () => {
  expect([0.21, 0.2, 0, -0.2, -0.21].map(bandOf)).toEqual(["support", "neutral", "neutral", "neutral", "oppose"]);
});

test("shares are whole percents with their count and interval", () => {
  expect(percent(0.536)).toBe("54%");
  expect(shareText(share(15, 28))).toBe("54% · 15 of 28");
  expect(intervalText(share(15, 28, 0.358, 0.705))).toBe("95% interval 36–71%");
});

test("scores have a sign, two decimals and a real minus, and zero has none", () => {
  expect([0.123, -0.4, 0, -0.001].map((score) => signed(score))).toEqual(["+0.12", "−0.40", "0.00", "0.00"]);
  expect([0.18, -0.09, 0.001].map(signedPoints)).toEqual(["+18", "−9", "0"]);
  expect([0.18, -0.01, 0.004].map(changeText)).toEqual(["+18 points", "−1 point", "No change"]);
});

test("numbers of a scale, counts, times and days read as a person would write them", () => {
  expect([6.84, 7, -2.96].map(plain)).toEqual(["6.8", "7", "−3"]);
  expect(scaleRange({ min: 0, max: 10 })).toBe("of 10");
  expect(scaleRange({ min: -3, max: 3 })).toBe("from −3 to 3");
  expect(counted(1, "reply", "replies")).toBe("1 reply");
  expect(counted(1200, "reply", "replies")).toBe("1,200 replies");
  expect([900, 59_400, 60_000, 200_000, 3_600_000, 5_400_000].map(duration)).toEqual(["0.9 s", "59 s", "1 min", "3 min 20 s", "1 h", "1 h 30 min"]);
  const now = new Date("2026-06-01T12:00:00Z");
  expect(dayText("2026-01-10T12:00:00Z", now)).toBe("10 Jan");
  expect(dayText("2025-12-10T12:00:00Z", now)).toBe("10 Dec 2025");
});

test("an outcome in one line says ties, answers without groups, and nothing without a final result", () => {
  const option = (name: string, count: number | null) => ({ option: name, latest: count === null ? null : share(count, 10), baseline: share(1, 10), change: null });
  const choice = (...options: ReturnType<typeof option>[]) =>
    outcomeLine({ kind: "choice", outcomeId: "o", prompt: "", options, top: null, segments: [], responses: null, baselineResponses: null });
  expect(choice(option("Stay", 7), option("Leave", 3))).toBe("Stay, 70% · 7 of 10");
  expect(choice(option("Stay", 5), option("Leave", 5))).toBe("Tied: Stay and Leave, 50% · 5 of 10 each");
  expect(choice(option("Stay", null))).toBe(null);
  expect(outcomeLine(undefined)).toBe(null);
  const open = (answered: number) => outcomeLine({ kind: "open", outcomeId: "o", prompt: "", answered, groups: [], ungrouped: [], responses: null, baselineResponses: null });
  expect(open(1)).toBe("1 answer");
  expect(open(0)).toBe(null);
});

test("the comparison starts with the two newest runs, the newest as what the change led to", () => {
  const run = (id: string, finishedAt: string) => ({ id, finishedAt }) as SimulationSummary;
  expect(latestPair([run("b", "2026-01-02"), run("c", "2026-01-03"), run("a", "2026-01-01")])).toEqual(["b", "c"]);
  expect(latestPair([run("a", "2026-01-01")])).toBe(null);
});

test("labels beside the chart keep apart and inside it, in their order", () => {
  const spread = spreadLabels([10, 12, 95], 20, 0, 100);
  expect(spread[1] - spread[0] >= 20 && spread[2] - spread[1] >= 20).toBe(true);
  expect(spread[0] >= 0 && spread[2] <= 100).toBe(true);
  const bands: Bands = { support: share(5, 10), neutral: share(3, 10), oppose: share(2, 10), meanStance: 0 };
  expect(bandCenters(bands).map((center) => Number(center.toFixed(2)))).toEqual([0.25, 0.65, 0.9]);
  expect(nearest([0, 50, 100], 80)).toBe(2);
});

const node = (agentId: string, x: number, y: number): GraphNode => ({ agentId, x, y, followers: 0 });
const nodes = [node("a", 0.1, 0.5), node("b", 0.5, 0.5), node("c", 0.9, 0.2)];

test("the graph finds people under the pointer and next to each other", () => {
  const size = { width: 600, height: 400 };
  const frame = frameOf(size, fitted);
  const at = onCanvas(nodes[1], frame);
  expect(nodeAt(nodes, frame, { x: at.x + 4, y: at.y }, 12)?.agentId).toBe("b");
  expect(nodeAt(nodes, frame, { x: at.x + 60, y: at.y }, 12)).toBe(null);
  expect(neighbour(nodes, nodes[0], "right")?.agentId).toBe("b");
  expect(neighbour(nodes, nodes[0], "left")).toBe(null);
});

test("zooming keeps what is under the pointer where it is, and never shows less than everything", () => {
  const size = { width: 600, height: 400 };
  const at = onCanvas(nodes[2], frameOf(size, fitted));
  const zoomed = zoomAround(fitted, size, at, 2);
  const after = onCanvas(nodes[2], frameOf(size, zoomed));
  expect(Math.abs(after.x - at.x) < 0.01 && Math.abs(after.y - at.y) < 0.01).toBe(true);
  expect(zoomAround(fitted, size, at, 0.1).scale).toBe(1);
});

test("segment names never touch, and long ones are cut", () => {
  const name = (text: string, x: number) => ({ text, width: 80, x, top: 100, bottom: 160 });
  const placed = placeNames([name("one", 200), name("two", 210), name("three", 220)], 600);
  for (const [index, one] of placed.entries()) {
    for (const other of placed.slice(index + 1)) {
      expect(Math.abs(one.y - other.y) >= 15 || Math.abs(one.x - other.x) >= 80).toBe(true);
    }
  }
  expect(placed.length).toBe(3);
  expect(placeNames([name("edge", 5)], 600)[0].x).toBe(48);
  expect(shortName("Visitors from the nearby towns and villages").length <= 28).toBe(true);
});

test("a point without a value parts the line in two", () => {
  expect(stretches([true, true, false, true])).toEqual([[0, 1], [3]]);
  expect(stretches([false, false])).toEqual([]);
});
