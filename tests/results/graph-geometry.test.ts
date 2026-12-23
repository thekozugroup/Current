/** Where people, lines and names are in the graph. */
import { expect, test } from "nsh/test";
import type { Graph, GraphFrame, GraphNode } from "../../src/api/types";
import { emphasis, followPairs, linesShown } from "../../src/viz/graph-drawing";
import {
  arrange, bringIntoView, differInSize, fitted, follow, frameOf, neighbour, nodeAt, onCanvas, placeNames, radiusScale, sameLayout, shortName, zoomAround,
} from "../../src/viz/graph-geometry";
import { findPeople } from "../../src/pages/simulation/graph/PeopleList";
import { actionRelations } from "../../src/pages/simulation/graph/relations";

const node = (agentId: string, x: number, y: number): GraphNode => ({ agentId, x, y, followers: 0 });
const nodes = [node("a", 0.1, 0.5), node("b", 0.5, 0.5), node("c", 0.9, 0.2)];
const size = { width: 600, height: 400 };

test("with a person selected, their own lines are the heaviest and the others step back", () => {
  const kinds = ["follow", "reply", "agree", "disagree"] as const;
  for (const kind of kinds) {
    const [plain, own, other] = [emphasis(kind, null), emphasis(kind, true), emphasis(kind, false)];
    expect(plain.opacity).toBe(1);
    expect(own.width > plain.width).toBe(true);
    expect(other.opacity < 0.5).toBe(true);
    for (const mine of kinds) expect(emphasis(mine, true).width > other.width).toBe(true);
  }
});

test("the graph finds people under the pointer and next to each other", () => {
  const frame = frameOf(size, fitted);
  const at = onCanvas(nodes[1], frame);
  expect(nodeAt(nodes, frame, { x: at.x + 4, y: at.y }, 12)?.agentId).toBe("b");
  expect(nodeAt(nodes, frame, { x: at.x + 60, y: at.y }, 12)).toBe(null);
  expect(neighbour(nodes, nodes[0], "right", 1.5)?.agentId).toBe("b");
  expect(neighbour(nodes, nodes[0], "left", 1.5)).toBe(null);
});

test("zooming keeps what is under the pointer where it is, and never shows less than everything", () => {
  const at = onCanvas(nodes[2], frameOf(size, fitted));
  const zoomed = zoomAround(fitted, size, at, 2);
  const after = onCanvas(nodes[2], frameOf(size, zoomed));
  expect(Math.abs(after.x - at.x) < 0.01 && Math.abs(after.y - at.y) < 0.01).toBe(true);
  expect(zoomAround(fitted, size, at, 0.1).scale).toBe(1);
});

test("someone outside the view comes into it, and someone inside moves nothing", () => {
  const zoomed = zoomAround(fitted, size, onCanvas(nodes[0], frameOf(size, fitted)), 4);
  const outside = onCanvas(nodes[2], frameOf(size, zoomed));
  expect(outside.x > size.width).toBe(true);
  const at = onCanvas(nodes[2], frameOf(size, bringIntoView(zoomed, size, outside)));
  expect(at.x > 0 && at.x < size.width && at.y > 0 && at.y < size.height).toBe(true);
  expect(bringIntoView(zoomed, size, { x: 300, y: 200 })).toEqual(zoomed);
});

test("the layout fills the pane, whatever its shape, and marks do not cover each other", () => {
  const crowd = Array.from({ length: 28 }, (_, index) => node(`p${index}`, 0.45 + (index % 4) * 0.03, 0.4 + (index % 5) * 0.05));
  for (const pane of [{ width: 616, height: 400 }, { width: 1200, height: 380 }, { width: 420, height: 700 }]) {
    const laid = arrange([...crowd, node("left", 0, 0), node("right", 1, 1)], pane, () => 6);
    const at = laid.map((one) => onCanvas(one, frameOf(pane, fitted)));
    at.forEach((one, index) => {
      expect(one.x >= 0 && one.x <= pane.width && one.y >= 0 && one.y <= pane.height).toBe(true);
      for (const other of at.slice(index + 1)) expect(Math.hypot(one.x - other.x, one.y - other.y) >= 14).toBe(true);
    });
    expect(Math.max(...at.map(({ x }) => x)) - Math.min(...at.map(({ x }) => x)) >= pane.width - 80).toBe(true);
  }
  expect(arrange([], size, () => 6)).toEqual([]);
});

/** `count` people in `groups` tight bunches on a ring, as the engine places them, with an empty middle. */
const bunches = (count: number, groups: number): GraphNode[] =>
  Array.from({ length: count }, (_, index) => {
    const [turn, aside] = [((index % groups) / groups) * Math.PI * 2, index * 2.4];
    return node(`p${index}`, 0.5 + Math.cos(turn) * 0.34 + Math.cos(aside) * 0.05, 0.5 + Math.sin(turn) * 0.34 + Math.sin(aside) * 0.05);
  });

test("the people of a segment stay together, and all segments fill the pane without covering each other", () => {
  for (const [count, groups] of [[28, 3], [120, 5], [200, 12]] as const) {
    const pane = { width: 616, height: 400 };
    const groupOf = (agentId: string) => String(Number(agentId.slice(1)) % groups);
    const at = arrange(bunches(count, groups), pane, () => 5, groupOf).map((one) => ({ ...onCanvas(one, frameOf(pane, fitted)), group: groupOf(one.agentId) }));
    at.forEach((one, index) => {
      for (const other of at.slice(index + 1)) expect(Math.hypot(one.x - other.x, one.y - other.y) >= 12).toBe(true);
    });
    // Whoever is nearest to someone is mostly of their own segment.
    const own = at.filter((one) => {
      const nearest = at.filter((other) => other !== one).sort((a, b) => Math.hypot(a.x - one.x, a.y - one.y) - Math.hypot(b.x - one.x, b.y - one.y))[0];
      return nearest.group === one.group;
    });
    expect(own.length / count >= 0.9).toBe(true);
    // Two segments are further apart than the people of one.
    const nearestIn = (same: boolean) => at.map((one) =>
      Math.min(...at.filter((other) => other !== one && (other.group === one.group) === same).map((other) => Math.hypot(other.x - one.x, other.y - one.y))));
    const typical = (gaps: number[]) => [...gaps].sort((x, y) => x - y)[Math.floor(gaps.length / 2)];
    expect(typical(nearestIn(false)) >= typical(nearestIn(true)) * 2).toBe(true);
    // Every part of the middle third has somebody, where the bunches had left it empty.
    const middle = at.filter(({ x, y }) => Math.abs(x - 308) < 130 && Math.abs(y - 200) < 90);
    expect(middle.length / count >= 0.15).toBe(true);
  }
});

test("marks are larger for more followers, and all the same where nobody has more than one more", () => {
  const followed = (counts: number[]) => counts.map((followers, index) => ({ ...node(`p${index}`, 0, 0), followers }));
  const some = followed([2, 3, 4, 6]);
  const sizes = some.map((one) => radiusScale(some)(one.followers));
  expect(differInSize(some)).toBe(true);
  // The most followed has at least three times the area of the least.
  expect(sizes[3] / sizes[0] >= Math.sqrt(3)).toBe(true);
  expect(sizes[0] < sizes[1] && sizes[1] < sizes[2]).toBe(true);
  const alike = followed([3, 4, 3]);
  expect(differInSize(alike)).toBe(false);
  expect(radiusScale(alike)(3)).toBe(radiusScale(alike)(4));
});

test("names keep their place beside the people while the graph is dragged and zoomed", () => {
  const pane = { width: 640, height: 420 };
  const before = frameOf(pane, fitted);
  const person = onCanvas({ x: 0.3, y: 0.7 }, before);
  for (const view of [fitted, { scale: 1, x: 40, y: -25 }, { scale: 2.5, x: 10, y: 60 }]) {
    const now = frameOf(pane, view);
    const [moved, there] = [follow(person, before, now), onCanvas({ x: 0.3, y: 0.7 }, now)];
    expect(Math.hypot(moved.x - there.x, moved.y - there.y) < 1e-9).toBe(true);
  }
});

test("a layout is only another one when somebody is somewhere else", () => {
  const layout: GraphNode[] = [{ agentId: "a", x: 0.2, y: 0.4, followers: 2 }, { agentId: "b", x: 0.6, y: 0.1, followers: 0 }];
  expect(sameLayout(layout, layout.map((one) => ({ ...one })))).toBe(true);
  expect(sameLayout(layout, layout.slice(1))).toBe(false);
  expect(sameLayout(layout, layout.map((one) => ({ ...one, x: one.x / 2 })))).toBe(false);
});

test("a segment's name is beside its own people, covers nobody, and is left out where there is no place", () => {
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

const agents = [
  { id: "a", name: "Ada Aalto", occupation: "Baker", segmentId: "one" },
  { id: "b", name: "Bram Berg", occupation: "Bus driver", segmentId: "two" },
  { id: "c", name: "Chidi Castell", occupation: "Baker", segmentId: "two" },
];
const graph = {
  agents,
  segments: [{ id: "one", name: "Residents" }, { id: "two", name: "Shop owners" }],
  follows: [{ followerId: "a", followeeId: "b" }, { followerId: "b", followeeId: "a" }, { followerId: "c", followeeId: "a" }],
} as unknown as Graph;
const act = (fromId: string, toId: string, kind: "reply" | "agree" | "disagree") => ({ fromId, toId, kind, postId: "p" });
const round = { stage: "round", round: 1, states: [], interactions: [act("a", "b", "agree"), act("a", "b", "agree"), act("c", "a", "disagree")] } as unknown as GraphFrame;
const quiet = { ...round, interactions: [] };

test("two who follow each other have one line", () => {
  expect(followPairs(graph.follows).length).toBe(2);
});

test("in a round the lines are what people did, and follow lines are those of a selected person", () => {
  expect(linesShown(graph, quiet, null)).toEqual(["follow"]);
  expect(linesShown(graph, round, null)).toEqual(["agree", "disagree"]);
  expect(linesShown(graph, round, "a")).toEqual(["follow", "agree", "disagree"]);
});

test("what the lines of a person mean is told by name, each name once", () => {
  expect(actionRelations(graph, round, "a")).toEqual([
    { label: "Agreed with", names: ["Bram Berg"] },
    { label: "Got disagreement from", names: ["Chidi Castell"] },
  ]);
  expect(actionRelations(graph, quiet, "a")).toEqual([]);
});

test("people are found by name, occupation and segment", () => {
  const found = (text: string) => findPeople(graph, text).map(({ id }) => id).join("");
  expect([found(""), found("ber"), found("baker"), found("baker shop"), found("nobody")]).toEqual(["abc", "b", "ac", "c", ""]);
});
