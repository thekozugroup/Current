import type { GraphNode } from "../api/types";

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
/** The legend and the name of the highest segment lie above the people. */
const TOP = 56;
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

/** How much nearer to each other two marks may come before the lists of `nearby` are out of date. */
const SLACK = 24;
/** For each mark the later ones that it could touch until one of them has moved by half of `SLACK`. */
function nearby(x: readonly number[], y: readonly number[], radius: readonly number[]): number[][] {
  return x.map((left, one) => {
    const [top, reach] = [y[one], radius[one] + APART + SLACK];
    const found: number[] = [];
    for (let other = one + 1; other < x.length; other++) {
      const far = reach + radius[other];
      if (Math.abs(x[other] - left) < far && Math.abs(y[other] - top) < far) found.push(other);
    }
    return found;
  });
}

/**
 * The layout stretched over the room there is in `size`, with marks that would cover each other moved apart. Who is
 * near whom stays as the engine placed them.
 */
export function arrange(nodes: readonly GraphNode[], size: Size, radiusOf: (followers: number) => number): GraphNode[] {
  if (nodes.length === 0 || size.width === 0) return [...nodes];
  const { width, height } = frameOf(size, fitted);
  const across = filled(nodes.map(({ x }) => x));
  const down = filled(nodes.map(({ y }) => y));
  const x = across.map((value) => value * width);
  const y = down.map((value) => value * height);
  const radius = nodes.map(({ followers }) => radiusOf(followers) * MARK_REACH);
  let near = nearby(x, y, radius);
  // Where everyone was when `near` was found.
  let [homeX, homeY] = [[...x], [...y]];
  const strayed = (one: number): boolean => Math.abs(x[one] - homeX[one]) > SLACK / 2 || Math.abs(y[one] - homeY[one]) > SLACK / 2;
  // A crowd gets fewer rounds.
  const rounds = Math.min(80, Math.ceil(4_000_000 / (nodes.length * nodes.length)));
  for (let round = 0, moved = true; moved && round < rounds; round++) {
    moved = false;
    for (let one = 0; one < x.length; one++) {
      for (let index = 0; index < near[one].length; index++) {
        const other = near[one][index];
        const wanted = radius[one] + radius[other] + APART;
        let dx = x[other] - x[one];
        let dy = y[other] - y[one];
        if (Math.abs(dx) >= wanted || Math.abs(dy) >= wanted) continue;
        const gap = Math.hypot(dx, dy);
        if (gap >= wanted - 0.01) continue;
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
        if (strayed(one) || strayed(other)) {
          near = nearby(x, y, radius);
          [homeX, homeY] = [[...x], [...y]];
          // Goes on after `other`, in the same order.
          index = near[one].filter((mate) => mate <= other).length - 1;
        }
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

/** Node radii in points: three sizes by followers, smaller in a crowd. */
export function radiusScale(nodes: readonly GraphNode[]): (followers: number) => number {
  const sorted = nodes.map((node) => node.followers).sort((a, b) => a - b);
  const middle = sorted[Math.floor(sorted.length / 3)] ?? 0;
  const high = sorted[Math.floor((sorted.length * 5) / 6)] ?? 0;
  const [small, medium, large] = nodes.length > 100 ? [3, 4.5, 6.5] : [4.5, 6.5, 9];
  return (followers) => (followers >= high && high > middle ? large : followers >= middle && middle > 0 ? medium : small);
}

const LONGEST_NAME = 28;
export const shortName = (name: string): string =>
  name.length <= LONGEST_NAME ? name : `${name.slice(0, LONGEST_NAME - 1).trimEnd()}\u2026`;

/** How far the letters of a name reach over and under its baseline. */
const ABOVE = 11;
const BELOW = 4;
const LINE = 15;
/** The legend lies over this. */
const LEGEND = 40;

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
  const placed: (Point & { group: string; text: string; width: number })[] = [];
  const distance = (at: Point, width: number, to: Point): number =>
    Math.hypot(Math.max(0, Math.abs(to.x - at.x) - width / 2), Math.max(0, at.y - ABOVE - to.y, to.y - at.y - BELOW));
  for (const { group, text, width } of names) {
    const own = people.filter((one) => one.group === group);
    if (own.length === 0) continue;
    const middle = own.reduce((sum, { x }) => sum + x, 0) / own.length;
    const level = own.reduce((sum, { y }) => sum + y, 0) / own.length;
    const over = (y: number, radius: number) => y - radius - 7;
    const under = (y: number, radius: number) => y + radius + 5 + ABOVE;
    const top = Math.min(...own.map(({ y, radius }) => over(y, radius)));
    const bottom = Math.max(...own.map(({ y, radius }) => under(y, radius)));
    const left = Math.min(...own.map(({ x, radius }) => x - radius)) - width / 2 - 8;
    const right = Math.max(...own.map(({ x, radius }) => x + radius)) + width / 2 + 8;
    const outer = [...own].sort((a, b) => Math.hypot(b.x - middle, b.y - level) - Math.hypot(a.x - middle, a.y - level));
    const places: Point[] = [
      ...[top, bottom, top - LINE, bottom + LINE].flatMap((y) => [0, -30, 30, -60, 60].map((aside) => ({ x: middle + aside, y }))),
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
      if (at.y - ABOVE < LEGEND || at.y + BELOW > size.height - 4) return false;
      const touches = placed.some((other) => Math.abs(other.y - at.y) < LINE && Math.abs(other.x - at.x) < (width + other.width) / 2 + 8);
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
