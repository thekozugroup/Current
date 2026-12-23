import { expect, test } from "nsh/test";
import type { Bands, Comparison, GraphNode, OpinionPoint, Phase, Progress, Responses, Share, SimulationSummary } from "../../src/api/types";
import { inputLines } from "../../src/pages/simulation/graph/InputsOutputs";
import { latestPair, needsNote, verdict } from "../../src/pages/space/Compare";
import { axisLabels, bandCenters, nearest, spreadLabels, stretches } from "../../src/viz/chart-geometry";
import { bandOf, dayText, duration, intervalText, phaseParts, phaseText, scaleRange, shareText } from "../../src/viz/format";
import { changeText, counted, percent, plain, signed, signedPoints } from "../../src/ui/numbers";
import { arrange, fitted, frameOf, neighbour, nodeAt, onCanvas, placeNames, shortName, zoomAround } from "../../src/viz/graph-geometry";
import { emphasis } from "../../src/viz/AgentGraph";
import { cardWidth } from "../../src/viz/OpinionChart";
import { divide, figureWidth, planLists, planRows } from "../../src/viz/share-rows";
import { fakeSimulation } from "./fake-results";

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
  expect([6.84, 7, -2.96].map((value) => plain(value))).toEqual(["6.8", "7", "−3"]);
  expect(scaleRange({ min: 0, max: 10 })).toBe("of 10");
  expect(scaleRange({ min: -3, max: 3 })).toBe("from −3 to 3");
  expect(counted(1, "reply", "replies")).toBe("1 reply");
  expect(counted(1200, "reply", "replies")).toBe("1,200 replies");
  expect([900, 59_400, 60_000, 200_000, 3_600_000, 5_400_000].map(duration)).toEqual(["0.9 s", "59 s", "1 min", "3 min 20 s", "1 h", "1 h 30 min"]);
  const now = new Date("2026-06-01T12:00:00Z");
  expect(dayText("2026-01-10T12:00:00Z", now)).toBe("10 Jan");
  expect(dayText("2025-12-10T12:00:00Z", now)).toBe("10 Dec 2025");
});

test("the inputs are one line for each kind, and only the question and the statement may take two", () => {
  const simulation = fakeSimulation();
  expect(inputLines(simulation).map(({ label, lines }) => `${label} ${lines}`)).toEqual([
    "Question 2", "Statement 2", "Background 1", "Factors 1", "People 1", "Events 1", "Model 1",
  ]);
  const bare = { ...simulation, proposition: "", config: { ...simulation.config, context: "", factors: [], events: [] } };
  expect(inputLines(bare).map(({ label }) => label)).toEqual(["Question", "People", "Model"]);
});

test("a comparison says whether chance could have made the difference, and when answers are missing", () => {
  const counted: Responses = { asked: 24, clear: 24, unclear: 0, noReply: 0, inDoubt: false };
  const some: Responses = { asked: 24, clear: 13, unclear: 11, noReply: 0, inDoubt: true };
  expect(verdict({ clear: true }, { a: counted, b: counted }, null)).toBe("Larger than chance alone would usually give");
  expect(verdict({ clear: false }, { a: counted, b: counted }, null)).toBe("The difference could be chance");
  expect(verdict({ clear: false }, { a: counted, b: counted }, "partialRun")).toBe("The difference could be chance. At least one of the runs did not finish");
  const few: Responses = { asked: 24, clear: 23, unclear: 1, noReply: 0, inDoubt: false };
  expect(verdict({ clear: true }, { a: counted, b: few }, null)).toBe("Larger than chance alone would usually give, counting clear answers only");
  expect(verdict({ clear: false }, { a: counted, b: some }, "missingAnswers")).toBe("Too many answers are missing to call this a clear difference");
});

test("a comparison explains itself only where the line under the difference is not enough", () => {
  const all: Responses = { asked: 24, clear: 24, unclear: 0, noReply: 0, inDoubt: false };
  const both = { a: all, b: all };
  const factor = { name: "Fee", a: "$40", b: "$55" };
  const plain = { factors: [factor], otherDifferences: [], caveat: null, supportResponses: both, decisions: [] } as unknown as Comparison;
  expect(needsNote(plain)).toBe(false);
  expect(needsNote({ ...plain, factors: [factor, { ...factor, name: "Closure" }] })).toBe(true);
  expect(needsNote({ ...plain, factors: [] })).toBe(true);
  expect(needsNote({ ...plain, otherDifferences: ["Number of people"] })).toBe(true);
  expect(needsNote({ ...plain, caveat: "partialRun" })).toBe(true);
  expect(needsNote({ ...plain, supportResponses: { a: all, b: { ...all, clear: 23, noReply: 1 } } })).toBe(true);
});

test("a run says what it is doing in the app's own words, with a count of the people a step asks", () => {
  const progress = (phase: Phase, message: string, stepDone = 0, stepTotal = 28): Progress => ({ phase, message, stepDone, stepTotal, round: 0, totalRounds: 6, fraction: 0 });
  const asking = progress("baseline", "Collecting first answers", 9);
  expect(phaseText(asking)).toBe("Collecting first answers, 9 of 28");
  // The comma goes with the words when those are cut, and never the count.
  expect(phaseParts(asking)).toEqual({ words: "First answers,", count: "9 of 28" });
  expect(phaseParts(progress("final", "Taking the final poll", 1200, 1500))).toEqual({ words: "Final poll,", count: "1,200 of 1,500" });
  expect(phaseParts(progress("rounds", "Round 4 of 6", 3, 17))).toEqual({ words: "Round 4 of 6", count: "" });
  // The steps of this one are requests, not people.
  expect(phaseText(progress("population", "Creating the people", 1, 3))).toBe("Creating the people");
});

test("the card of a point holds each share on one line", () => {
  const bands = (count: number, total: number): Bands => ({ support: share(count, total), neutral: share(0, total), oppose: share(0, total), meanStance: 0 });
  // The mark and the longest name take 67 points, the edges 22.
  for (const [count, total, text] of [[13, 28, "46% \u00b7 13 of 28"], [1200, 1200, "100% \u00b7 1200 of 1200"]] as const) {
    expect(cardWidth(bands(count, total)) >= 89 + figureWidth(text, 11)).toBe(true);
  }
});

test("with a person selected, their own lines are the heaviest and the others step back", () => {
  for (const kind of ["follow", "reply", "agree", "disagree"] as const) {
    const [plain, own, other] = [emphasis(kind, null), emphasis(kind, true), emphasis(kind, false)];
    expect(plain.opacity).toBe(1);
    expect(own.width > plain.width).toBe(true);
    expect(other.opacity < 0.5).toBe(true);
    for (const mine of ["follow", "reply", "agree", "disagree"] as const) expect(emphasis(mine, true).width > other.width).toBe(true);
  }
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
  expect(neighbour(nodes, nodes[0], "right", 1.5)?.agentId).toBe("b");
  expect(neighbour(nodes, nodes[0], "left", 1.5)).toBe(null);
});

test("zooming keeps what is under the pointer where it is, and never shows less than everything", () => {
  const size = { width: 600, height: 400 };
  const at = onCanvas(nodes[2], frameOf(size, fitted));
  const zoomed = zoomAround(fitted, size, at, 2);
  const after = onCanvas(nodes[2], frameOf(size, zoomed));
  expect(Math.abs(after.x - at.x) < 0.01 && Math.abs(after.y - at.y) < 0.01).toBe(true);
  expect(zoomAround(fitted, size, at, 0.1).scale).toBe(1);
});

test("the layout fills the pane, whatever its shape, and marks do not cover each other", () => {
  const crowd = Array.from({ length: 28 }, (_, index) => node(`p${index}`, 0.45 + (index % 4) * 0.03, 0.4 + (index % 5) * 0.05));
  for (const size of [{ width: 616, height: 400 }, { width: 1200, height: 380 }, { width: 420, height: 700 }]) {
    const laid = arrange([...crowd, node("left", 0, 0), node("right", 1, 1)], size, () => 6);
    const at = laid.map((one) => onCanvas(one, frameOf(size, fitted)));
    at.forEach((one, index) => {
      expect(one.x >= 0 && one.x <= size.width && one.y >= 0 && one.y <= size.height).toBe(true);
      for (const other of at.slice(index + 1)) expect(Math.hypot(one.x - other.x, one.y - other.y) >= 14).toBe(true);
    });
    expect(Math.max(...at.map(({ x }) => x)) - Math.min(...at.map(({ x }) => x)) >= size.width - 80).toBe(true);
  }
  expect(arrange([], { width: 600, height: 400 }, () => 6)).toEqual([]);
});

test("a segment's name is beside its own people, covers nobody, and is left out where there is no place", () => {
  const size = { width: 600, height: 400 };
  const mark = (group: string, x: number, y: number) => ({ group, x, y, radius: 7 });
  const people = [mark("a", 150, 150), mark("a", 170, 190), mark("b", 160, 120), mark("b", 400, 300), mark("b", 430, 280)];
  const names = [{ group: "a", text: "One", width: 60 }, { group: "b", text: "Two", width: 60 }];
  const placed = placeNames(names, people, size);
  expect(placed.length).toBe(2);
  for (const { x, y, group } of placed) {
    const away = (one: (typeof people)[number]) => Math.hypot(Math.max(0, Math.abs(one.x - x) - 30), Math.max(0, y - 11 - one.y, one.y - y - 4));
    for (const one of people) expect(away(one) >= one.radius).toBe(true);
    expect([...people].sort((a, b) => away(a) - away(b))[0].group).toBe(group);
  }
  const packed = Array.from({ length: 400 }, (_, index) => mark(index === 210 ? "a" : "b", (index % 25) * 24, Math.floor(index / 25) * 24));
  expect(placeNames([names[0]], packed, size)).toEqual([]);
  expect(shortName("Visitors from the nearby towns and villages").length <= 28).toBe(true);
});

test("the axis names the first round as one and goes on at a regular step", () => {
  const point = (stage: OpinionPoint["stage"], round: number) => ({ stage, round }) as OpinionPoint;
  const run = (rounds: number) => [point("baseline", 0), ...Array.from({ length: rounds }, (_, index) => point("round", index + 1)), point("final", rounds)];
  const labels = (rounds: number, width: number) => {
    const points = run(rounds);
    return axisLabels(points, points.map((_, index) => (index / (points.length - 1)) * width), [0, width], (text) => text.length * 6).map(({ text }) => text);
  };
  expect(labels(3, 600)).toEqual(["First answers", "Round 1", "2", "3", "Final poll"]);
  for (const [rounds, width] of [[6, 270], [10, 270], [20, 500]] as const) {
    const shown = labels(rounds, width);
    expect([shown[0].split(" ")[0], shown.at(-1)!.split(" ")[0]]).toEqual(["First", "Final"]);
    expect(shown[1].startsWith("Round ")).toBe(true);
    const numbers = shown.slice(1, -1).map((text) => Number(text.replace("Round ", "")));
    expect(numbers.length >= 2).toBe(true);
    expect(new Set(numbers.slice(1).map((round, index) => round - numbers[index])).size <= 1).toBe(true);
  }
});

test("rows of shares give a name the room it needs before a bar", () => {
  const long = { name: "Someone standing by to help at the machines", value: "43% \u00b7 12" };
  const short = { name: "Yes", value: "57% \u00b7 16" };
  expect(planRows([short, short], 300, 100).forms).toEqual(["tall", "tall"]);
  expect(planRows([long, short], 300, 100).forms).toEqual(["stacked", "stacked"]);
  // Every row is laid out as the longest name needs, or loses its bar where that shows more rows.
  expect(planRows([long, short, short], 300, 120).forms).toEqual(["stacked", "stacked", "stacked"]);
  const wide = { ...long, value: "39% \u00b7 11" };
  expect(planRows([short, wide, short], 210, 92).forms).toEqual(["bare", "wrapped", "bare"]);
  expect(planRows([short, wide, short], 310, 90).forms).toEqual(["low", "lowWrapped", "low"]);
  // A list that keeps its bars shows fewer rows, and a name that is too long for its line takes two.
  expect(planRows([long, short, short], 300, 86, { bars: true, restElsewhere: true })).toEqual({ ...planRows([long, short], 300, 86), rest: 1 });
  expect(planRows([short, wide], 210, 92, { bars: true }).forms).toEqual(["stacked", "folded"]);
  const barred = ["tall", "stacked", "folded", "low", "lowWrapped"];
  const hasBar = (form: string) => barred.includes(form);
  for (let height = 20; height <= 200; height += 4) {
    for (const items of [[long, short, short, short, short], [short, wide, short], [wide, wide]]) {
      const { forms, rest } = planRows(items, 260, height);
      expect(forms.length + rest).toBe(items.length);
      expect(new Set(forms.map(hasBar)).size).toBe(1);
      expect(planRows(items, 260, height, { bars: true }).forms.every(hasBar)).toBe(true);
      // The lists of one widget have one rule.
      const lists = planLists([items, [], [short, short]], 260, height);
      expect(new Set(lists.flatMap(({ forms: own }) => own.map(hasBar))).size).toBe(1);
    }
  }
  expect(divide([20, 200, 60], 180)).toEqual([20, 100, 60]);
});

test("a point without a value parts the line in two", () => {
  expect(stretches([true, true, false, true])).toEqual([[0, 1], [3]]);
  expect(stretches([false, false])).toEqual([]);
});
