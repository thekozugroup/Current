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

/** Everything in view, as the graph starts. */
export const fitted: ViewState = { scale: 1, x: 0, y: 0 };

const MARGIN = 32;
/** The legend and the name of the highest segment lie above the people. */
const TOP = 56;
/** The engine lays people out on a sheet three wide and two high. */
const ASPECT = 3 / 2;
const MAX_SCALE = 6;

/** The largest three by two frame inside `size`, moved and scaled by `view`. */
export function frameOf(size: Size, view: ViewState): Frame {
  const width = Math.max(1, Math.min(size.width - MARGIN * 2, (size.height - MARGIN - TOP) * ASPECT));
  const height = width / ASPECT;
  return {
    x: (size.width - width * view.scale) / 2 + view.x,
    y: (size.height + TOP - MARGIN - height * view.scale) / 2 + view.y,
    width: width * view.scale,
    height: height * view.scale,
  };
}

export const onCanvas = (at: Point, frame: Frame): Point => ({
  x: frame.x + at.x * frame.width,
  y: frame.y + at.y * frame.height,
});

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

/** The next node in a direction from `from`: near, and more ahead than aside. */
export function neighbour(nodes: readonly GraphNode[], from: GraphNode, direction: Direction): GraphNode | null {
  const step = steps[direction];
  let best: GraphNode | null = null;
  let least = Infinity;
  for (const node of nodes) {
    const x = (node.x - from.x) * ASPECT;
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

/** Where the people of a segment are: their middle, and the highest and lowest of them. */
export interface Cluster {
  x: number;
  top: number;
  bottom: number;
}

export function clustersOf(
  nodes: readonly GraphNode[],
  segmentOf: (agentId: string) => string | null,
): Map<string, Cluster> {
  const groups = new Map<string, GraphNode[]>();
  for (const node of nodes) {
    const segment = segmentOf(node.agentId);
    if (segment !== null) groups.set(segment, [...(groups.get(segment) ?? []), node]);
  }
  return new Map(
    [...groups].map(([segment, members]) => [
      segment,
      {
        x: members.reduce((sum, node) => sum + node.x, 0) / members.length,
        top: Math.min(...members.map((node) => node.y)),
        bottom: Math.max(...members.map((node) => node.y)),
      },
    ]),
  );
}

const LONGEST_NAME = 28;
export const shortName = (name: string): string =>
  name.length <= LONGEST_NAME ? name : `${name.slice(0, LONGEST_NAME - 1).trimEnd()}\u2026`;

const NAME_HEIGHT = 15;

/**
 * Puts each name over its people, or under them, or a line further away, wherever it touches no name placed
 * before it. A name with no free place is left out: the pointer on a person still tells their segment.
 */
export function placeNames(
  names: readonly { text: string; width: number; x: number; top: number; bottom: number }[],
  width: number,
): (Point & { text: string })[] {
  const placed: { text: string; x: number; y: number; width: number }[] = [];
  for (const name of names) {
    const half = name.width / 2;
    const x = Math.min(Math.max(name.x, half + 8), Math.max(half + 8, width - half - 8));
    const free = [name.top, name.bottom, name.top - NAME_HEIGHT, name.bottom + NAME_HEIGHT].find((y) =>
      placed.every(
        (other) => Math.abs(other.y - y) >= NAME_HEIGHT || Math.abs(other.x - x) >= half + other.width / 2 + 8,
      ),
    );
    if (free !== undefined) placed.push({ text: name.text, x, y: free, width: name.width });
  }
  return placed.map(({ text, x, y }) => ({ text, x, y }));
}
