import type { GraphNode } from "../api/types";
import { grown } from "../ui/text-size";

export interface Point {
  x: number;
  y: number;
}
export interface Size {
  width: number;
  height: number;
}
/** Where the layout lies on the canvas: a layout position times `width` and `height`, plus `x` and `y`. */
export interface Frame extends Point, Size {}
/** What the person zoomed and moved to, on top of the frame that fits. */
export interface ViewState extends Point {
  scale: number;
}

/** Whether two layouts have the same people at the same places. A run gives the same layout again after every round. */
export const sameLayout = (a: readonly GraphNode[], b: readonly GraphNode[]): boolean =>
  a === b ||
  (a.length === b.length &&
    a.every((node, index) => {
      const other = b[index];
      return node.agentId === other.agentId && node.x === other.x && node.y === other.y && node.followers === other.followers;
    }));
export const sameSize = (a: Size, b: Size): boolean => a.width === b.width && a.height === b.height;

/** Everything in view, as the graph starts. */
export const fitted: ViewState = { scale: 1, x: 0, y: 0 };

const MARGIN = 32;
/** The name of the highest segment lies above the people. */
const TOP = 40;
/** What stays free between two marks. */
const APART = 4;
/** How much further a mark reaches than its radius: a diamond is wider than a circle of the same area. */
export const MARK_REACH = 1.2;
const MAX_SCALE = 6;

/** The room for people inside `size`, moved and scaled by `view`. */
export function frameOf(size: Size, view: ViewState): Frame {
  const width = Math.max(1, size.width - MARGIN * 2);
  const height = Math.max(1, size.height - MARGIN - TOP);
  return {
    x: (size.width - width * view.scale) / 2 + view.x,
    y: (size.height + TOP - MARGIN - height * view.scale) / 2 + view.y,
    width: width * view.scale,
    height: height * view.scale,
  };
}

/** Where a place on the canvas went when the frame under it changed from `before` to `now`. */
export const follow = (at: Point, before: Frame, now: Frame): Point => ({
  x: now.x + ((at.x - before.x) / before.width) * now.width,
  y: now.y + ((at.y - before.y) / before.height) * now.height,
});

export const onCanvas = (at: Point, frame: Frame): Point => ({
  x: frame.x + at.x * frame.width,
  y: frame.y + at.y * frame.height,
});

/** Each axis of the layout from 0 to 1, unless everyone is at about the same place on it. */
function filled(values: readonly number[]): number[] {
  const low = Math.min(...values);
  const range = Math.max(...values) - low;
  return range < 0.2 ? [...values] : values.map((value) => (value - low) / range);
}

const clamp = (value: number, limit: number): number => Math.min(limit, Math.max(0, value));

/** The part of the canvas that the discs of all segments cover together. */
const COVER = 0.64;
/** From this many people on the graph is a crowd, with smaller marks. */
const CROWD = 100;
/**
 * How far into its disc the people of a segment reach. The rest is the gap that makes them a group, which has to be
 * wider where few people stand far from each other.
 */
const insideOf = (count: number): number => (count > CROWD ? 0.76 : 0.6);
/** How much further apart people of two segments stay than people of one, where there is room. */
const BETWEEN = 1.9;

/** The mean of some values. */
const middleOf = (values: readonly number[]): number => values.reduce((sum, value) => sum + value, 0) / values.length;

/**
 * Where everybody goes on an area of 1 by 1. The people of each segment get a disc of their own, as large as their
 * number asks for and as near to where the engine put them as the other discs allow, so that they fill the area and
 * the lines between segments are short. Within the disc everyone keeps their place among the others.
 */
function spread(nodes: readonly GraphNode[], groups: readonly (readonly number[])[]): { x: number[]; y: number[] } {
  const x = filled(nodes.map((node) => node.x));
  const y = filled(nodes.map((node) => node.y));
  if (groups.length < 2) return { x, y };
  const discs = groups.map((members) => ({
    members,
    // The middle of the engine's disc, and the middle of the one it gets here.
    from: { x: middleOf(members.map((one) => nodes[one].x)), y: middleOf(members.map((one) => nodes[one].y)) },
    at: { x: middleOf(members.map((one) => x[one])), y: middleOf(members.map((one) => y[one])) },
    radius: Math.min(0.5, Math.sqrt((COVER * members.length) / nodes.length / Math.PI)),
  }));
  for (let round = 0; round < 60; round++) {
    discs.forEach((one, index) => {
      for (const other of discs.slice(index + 1)) {
        const wanted = one.radius + other.radius;
        const [dx, dy] = [other.at.x - one.at.x, other.at.y - one.at.y];
        const gap = Math.hypot(dx, dy);
        if (gap >= wanted) continue;
        // Two at one point part in a direction of their own.
        const [ex, ey] = gap < 1e-6 ? [Math.cos(index), Math.sin(index)] : [dx / gap, dy / gap];
        const push = (wanted - gap) / 2;
        one.at = { x: one.at.x - ex * push, y: one.at.y - ey * push };
        other.at = { x: other.at.x + ex * push, y: other.at.y + ey * push };
      }
    });
    for (const disc of discs) {
      disc.at = {
        x: Math.min(1 - disc.radius, Math.max(disc.radius, disc.at.x)),
        y: Math.min(1 - disc.radius, Math.max(disc.radius, disc.at.y)),
      };
    }
  }
  for (const { members, from, at, radius } of discs) {
    // The engine's area is half as wide again as high.
    const aside = members.map((one) => ({ one, x: (nodes[one].x - from.x) * 1.5, y: nodes[one].y - from.y }));
    const reach = Math.max(1e-6, ...aside.map((offset) => Math.hypot(offset.x, offset.y))) / insideOf(nodes.length);
    for (const offset of aside) {
      x[offset.one] = at.x + (offset.x / reach) * radius;
      y[offset.one] = at.y + (offset.y / reach) * radius;
    }
  }
  return { x, y };
}

/** Rounds of moving people apart. It ends sooner once nobody is noticeably too near to another. */
const ROUNDS = 40;
/** What two people may be too near by, in points. */
const NEAR_ENOUGH = 0.25;

/**
 * The layout spread over the room there is in `size`, with everyone at a distance from the next. Who is near whom stays
 * as the engine placed them. `groupOf` is the segment of a person, whose people stay together.
 */
export function arrange(
  nodes: readonly GraphNode[],
  size: Size,
  radiusOf: (followers: number) => number,
  groupOf: (agentId: string) => string | null = () => null,
): GraphNode[] {
  if (nodes.length === 0 || size.width === 0) return [...nodes];
  const { width, height } = frameOf(size, fitted);
  const members = new Map<string | null, number[]>();
  const group = nodes.map(({ agentId }, index) => {
    const id = groupOf(agentId);
    members.set(id, [...(members.get(id) ?? []), index]);
    return id;
  });
  const placed = spread(nodes, [...members.values()]);
  const x = placed.x.map((value) => value * width);
  const y = placed.y.map((value) => value * height);
  const radius = nodes.map(({ followers }) => radiusOf(followers) * MARK_REACH);
  // As far apart as an even crowd would be, if there is more room than their marks need.
  const even = members.size < 2 ? 0 : 0.8 * insideOf(nodes.length) * Math.sqrt((COVER * width * height) / nodes.length);
  const wantedOf = (one: number, other: number): number =>
    Math.max(radius[one] + radius[other] + APART, group[one] === group[other] ? even : even * BETWEEN);
  const reach = Math.max(Math.max(...radius) * 2 + APART, even * BETWEEN);
  const order = nodes.map((_, index) => index);
  for (let round = 0, moved = true; moved && round < ROUNDS; round++) {
    moved = false;
    // From left to right, so that whoever is too far aside ends the search.
    order.sort((one, other) => x[one] - x[other]);
    for (let at = 0; at < order.length; at++) {
      const one = order[at];
      for (let next = at + 1; next < order.length; next++) {
        const other = order[next];
        let dx = x[other] - x[one];
        if (dx >= reach) break;
        let dy = y[other] - y[one];
        if (dy >= reach || dy <= -reach) continue;
        const wanted = wantedOf(one, other);
        const gap = Math.hypot(dx, dy);
        if (gap >= wanted - NEAR_ENOUGH) continue;
        let distance = gap;
        if (gap < 0.01) {
          // Two at one point part in a direction of their own.
          dx = Math.cos(one * 2.4 + other);
          dy = Math.sin(one * 2.4 + other);
          distance = 1;
        }
        const push = (wanted - gap) / 2 / distance;
        x[one] = clamp(x[one] - dx * push, width);
        y[one] = clamp(y[one] - dy * push, height);
        x[other] = clamp(x[other] + dx * push, width);
        y[other] = clamp(y[other] + dy * push, height);
        moved = true;
      }
    }
  }
  return nodes.map((node, index) => ({ ...node, x: x[index] / width, y: y[index] / height }));
}

/** Zooms by `factor`, keeping what is under `at` in its place. */
export function zoomAround(view: ViewState, size: Size, at: Point, factor: number): ViewState {
  const scale = Math.min(MAX_SCALE, Math.max(1, view.scale * factor));
  if (scale === 1) return fitted;
  const grown = scale / view.scale;
  const middle = { x: size.width / 2, y: (size.height + TOP - MARGIN) / 2 };
  return {
    scale,
    x: at.x - middle.x - (at.x - middle.x - view.x) * grown,
    y: at.y - middle.y - (at.y - middle.y - view.y) * grown,
  };
}

/** Moves the view as little as it takes to have the place `at` clear of the edges. */
export function bringIntoView(view: ViewState, size: Size, at: Point): ViewState {
  const by = (place: number, low: number, high: number) => (place < low ? low - place : place > high ? high - place : 0);
  return {
    scale: view.scale,
    x: view.x + by(at.x, MARGIN, size.width - MARGIN),
    y: view.y + by(at.y, TOP, size.height - MARGIN),
  };
}

/** The node nearest to `at` within `reach` points, or `null`. */
export function nodeAt(nodes: readonly GraphNode[], frame: Frame, at: Point, reach: number): GraphNode | null {
  let best: GraphNode | null = null;
  let closest = reach;
  for (const node of nodes) {
    const place = onCanvas(node, frame);
    const distance = Math.hypot(place.x - at.x, place.y - at.y);
    if (distance <= closest) {
      best = node;
      closest = distance;
    }
  }
  return best;
}

export type Direction = "left" | "right" | "up" | "down";
const steps: Record<Direction, Point> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  up: { x: 0, y: -1 },
  down: { x: 0, y: 1 },
};

/** The next node in a direction from `from`: near, and more ahead than aside. `aspect` is the width of the frame by its height. */
export function neighbour(nodes: readonly GraphNode[], from: GraphNode, direction: Direction, aspect: number): GraphNode | null {
  const step = steps[direction];
  let best: GraphNode | null = null;
  let least = Infinity;
  for (const node of nodes) {
    const x = (node.x - from.x) * aspect;
    const y = node.y - from.y;
    const ahead = x * step.x + y * step.y;
    if (ahead <= 1e-6) continue;
    const aside = Math.abs(x * step.y) + Math.abs(y * step.x);
    const cost = ahead + aside * 2;
    if (cost < least) {
      best = node;
      least = cost;
    }
  }
  return best;
}

/** Whether marks are larger for more followers. A difference of one would look like more than it is. */
export function differInSize(nodes: readonly GraphNode[]): boolean {
  const followers = nodes.map((node) => node.followers);
  return Math.max(...followers) - Math.min(...followers) > 1;
}

/** Node radii in points: from the fewest followers here to the most, smaller in a crowd. */
export function radiusScale(nodes: readonly GraphNode[]): (followers: number) => number {
  const [small, large] = nodes.length > CROWD ? [4.5, 9] : [6.5, 13];
  if (!differInSize(nodes)) return () => (small + large) / 2 - 1;
  const fewest = Math.min(...nodes.map((node) => node.followers));
  const most = Math.max(...nodes.map((node) => node.followers));
  return (followers) => small + ((large - small) * (followers - fewest)) / (most - fewest);
}

const LONGEST_NAME = 28;
export const shortName = (name: string): string =>
  name.length <= LONGEST_NAME ? name : `${name.slice(0, LONGEST_NAME - 1).trimEnd()}\u2026`;

/** How far the letters of a name reach over and under its baseline. */
const letters = () => ({ above: grown(11), below: grown(4), line: grown(15) });
/** What stays free between a name and the edge. */
const EDGE = 4;

/** A mark on the canvas and the segment its person is in. */
export interface Mark extends Point {
  radius: number;
  group: string | null;
}

/**
 * Puts the name of each segment beside its people: over, under or next to all of them, or else next to one of them. It
 * takes the first place where the name covers nobody and no other name and where the person nearest to it is one of its
 * own. A name without such a place is left out: the pointer on a person still tells their segment.
 */
export function placeNames(
  names: readonly { group: string; text: string; width: number }[],
  people: readonly Mark[],
  size: Size,
): (Point & { group: string; text: string })[] {
  const { above, below, line } = letters();
  const placed: (Point & { group: string; text: string; width: number })[] = [];
  const distance = (at: Point, width: number, to: Point): number =>
    Math.hypot(Math.max(0, Math.abs(to.x - at.x) - width / 2), Math.max(0, at.y - above - to.y, to.y - at.y - below));
  for (const { group, text, width } of names) {
    const own = people.filter((one) => one.group === group);
    if (own.length === 0) continue;
    const middle = own.reduce((sum, { x }) => sum + x, 0) / own.length;
    const level = own.reduce((sum, { y }) => sum + y, 0) / own.length;
    const over = (y: number, radius: number) => y - radius - 7;
    const under = (y: number, radius: number) => y + radius + 5 + above;
    const top = Math.min(...own.map(({ y, radius }) => over(y, radius)));
    const bottom = Math.max(...own.map(({ y, radius }) => under(y, radius)));
    const left = Math.min(...own.map(({ x, radius }) => x - radius)) - width / 2 - 8;
    const right = Math.max(...own.map(({ x, radius }) => x + radius)) + width / 2 + 8;
    const outer = [...own].sort((a, b) => Math.hypot(b.x - middle, b.y - level) - Math.hypot(a.x - middle, a.y - level));
    const places: Point[] = [
      ...[top, bottom, top - line, bottom + line].flatMap((y) => [0, -30, 30, -60, 60].map((aside) => ({ x: middle + aside, y }))),
      { x: left, y: level },
      { x: right, y: level },
      ...outer.flatMap(({ x, y, radius }) => [
        { x, y: over(y, radius) },
        { x, y: under(y, radius) },
        { x: x - radius - 8 - width / 2, y: y + 4 },
        { x: x + radius + 8 + width / 2, y: y + 4 },
      ]),
    ];
    const free = places.find((at) => {
      if (at.x - width / 2 < 8 || at.x + width / 2 > size.width - 8) return false;
      if (at.y - above < EDGE || at.y + below > size.height - EDGE) return false;
      const touches = placed.some((other) => Math.abs(other.y - at.y) < line && Math.abs(other.x - at.x) < (width + other.width) / 2 + 8);
      if (touches) return false;
      let nearest: Mark | null = null;
      let least = Infinity;
      for (const one of people) {
        const away = distance(at, width, one);
        if (away < one.radius + 2) return false;
        if (away - one.radius < least) {
          least = away - one.radius;
          nearest = one;
        }
      }
      return nearest?.group === group;
    });
    if (free) placed.push({ group, text, width, ...free });
  }
  return placed.map(({ group, text, x, y }) => ({ group, text, x, y }));
}
