/** Draws the people of a simulation and the lines between them. Input and state are in `AgentGraph.tsx`. */
import { token, type CanvasRenderingContext2D } from "nsh";
import type { Graph, GraphFrame, GraphNode, Interaction, InteractionKind } from "../api/types";
import type { Position } from "./format";
import { follow, MARK_REACH, onCanvas, placeNames, shortName, type Frame, type Mark, type Point, type Size } from "./graph-geometry";
import { canvasFont, drawView } from "./marks";

/** Above this many people all follow lines at once say nothing, so they wait for a selected person. */
const FOLLOWS_LIMIT = 120;
export const isCrowded = (graph: Graph): boolean => graph.agents.length > FOLLOWS_LIMIT;

/** The kinds of line between people: who follows whom, and what they did in a round. */
export type LineKind = "follow" | InteractionKind;
type LineColor = "track" | "subtle-foreground" | "data-support" | "data-oppose";
/** Every kind differs from the others in more than its colour, and only what was done in a round has an arrow. */
const lineStyles: Record<LineKind, { name: string; color: LineColor; width: number; dash: number[] }> = {
  follow: { name: "Follows", color: "track", width: 1, dash: [] },
  reply: { name: "Replies to", color: "subtle-foreground", width: 2, dash: [] },
  agree: { name: "Agrees with", color: "data-support", width: 2, dash: [2, 3] },
  disagree: { name: "Disagrees with", color: "data-oppose", width: 2, dash: [7, 4] },
};
const lineOrder: LineKind[] = ["follow", "reply", "agree", "disagree"];
export const lineName = (kind: LineKind): string => lineStyles[kind].name;

function useLine(cx: CanvasRenderingContext2D, kind: LineKind): void {
  const { color, width, dash } = lineStyles[kind];
  cx.strokeStyle = token(color);
  cx.lineWidth = width;
  cx.setLineDash(dash);
}

/**
 * How a line is drawn while a person is selected: their own lines are the heaviest on screen, and those between
 * others step back. `own` is null while nobody is selected.
 */
export function emphasis(kind: LineKind, own: boolean | null): { width: number; opacity: number } {
  const { width } = lineStyles[kind];
  if (own === null) return { width, opacity: 1 };
  if (own) return { width: width + 0.5, opacity: 1 };
  return { width: 1, opacity: 0.4 };
}

/** Draws the arrow of a line from `a` to `b`, a little past its middle and clear of both ends. */
function drawHead(cx: CanvasRenderingContext2D, kind: LineKind, a: Point, b: Point): void {
  const angle = Math.atan2(b.y - a.y, b.x - a.x);
  const tip = { x: a.x + (b.x - a.x) * 0.55, y: a.y + (b.y - a.y) * 0.55 };
  cx.fillStyle = token(lineStyles[kind].color);
  cx.beginPath();
  cx.moveTo(tip.x + Math.cos(angle) * 4.5, tip.y + Math.sin(angle) * 4.5);
  cx.lineTo(tip.x + Math.cos(angle + 2.4) * 5, tip.y + Math.sin(angle + 2.4) * 5);
  cx.lineTo(tip.x + Math.cos(angle - 2.4) * 5, tip.y + Math.sin(angle - 2.4) * 5);
  cx.closePath();
  cx.fill();
}

/** The kinds of line on screen: a frame without replies has none to explain. */
export function linesShown(graph: Graph, frame: GraphFrame | null, selected: string | null): LineKind[] {
  const follows = isCrowded(graph)
    ? selected !== null && graph.follows.some(({ followerId, followeeId }) => followerId === selected || followeeId === selected)
    : graph.follows.length > 0;
  return lineOrder.filter((kind) =>
    kind === "follow" ? follows : (frame?.interactions ?? []).some((action) => action.kind === kind),
  );
}

/** Where everybody is on the canvas, by their id. */
export interface Places {
  nodes: ReadonlyMap<string, GraphNode>;
  frame: Frame;
}

function lineBetween(cx: CanvasRenderingContext2D, { nodes, frame }: Places, from: string, to: string): void {
  const a = nodes.get(from);
  const b = nodes.get(to);
  if (!a || !b) return;
  const start = onCanvas(a, frame);
  const end = onCanvas(b, frame);
  cx.moveTo(start.x, start.y);
  cx.lineTo(end.x, end.y);
}

/** Draws who follows whom, fainter while a person is selected. A crowd has none. */
export function drawFollows(cx: CanvasRenderingContext2D, graph: Graph, places: Places, selected: string | null): void {
  if (isCrowded(graph)) return;
  useLine(cx, "follow");
  // Many lines over each other would turn into a surface, and those of a selected person stand out.
  const opacity = Math.min(0.7, Math.max(0.3, 60 / graph.follows.length));
  cx.globalAlpha = opacity * emphasis("follow", selected === null ? null : false).opacity;
  cx.beginPath();
  for (const { followerId, followeeId } of graph.follows) lineBetween(cx, places, followerId, followeeId);
  cx.stroke();
}

/** Draws who the selected person follows and who follows them. */
export function drawOwnFollows(cx: CanvasRenderingContext2D, graph: Graph, places: Places, selected: string): void {
  useLine(cx, "follow");
  cx.lineWidth = emphasis("follow", true).width;
  cx.beginPath();
  for (const { followerId, followeeId } of graph.follows) {
    if (followerId === selected || followeeId === selected) lineBetween(cx, places, followerId, followeeId);
  }
  cx.stroke();
}

/** Draws what people did to each other at one point of the run. */
export function drawInteractions(cx: CanvasRenderingContext2D, interactions: readonly Interaction[], places: Places, selected: string | null): void {
  const isOwn = ({ fromId, toId }: Interaction) => (selected === null ? null : fromId === selected || toId === selected);
  // A selected person's own lines go over those of the others.
  for (const own of selected === null ? [null] : [false, true]) {
    const drawn = interactions.filter((action) => isOwn(action) === own);
    for (const kind of ["reply", "agree", "disagree"] as const) {
      const { width, opacity } = emphasis(kind, own);
      useLine(cx, kind);
      cx.lineWidth = width;
      cx.globalAlpha = opacity;
      cx.beginPath();
      for (const action of drawn) {
        if (action.kind === kind) lineBetween(cx, places, action.fromId, action.toId);
      }
      cx.stroke();
    }
    cx.setLineDash([]);
    // The arrow points to the author.
    for (const action of drawn) {
      const from = places.nodes.get(action.fromId);
      const to = places.nodes.get(action.toId);
      if (from && to) drawHead(cx, action.kind, onCanvas(from, places.frame), onCanvas(to, places.frame));
    }
  }
  cx.globalAlpha = 1;
}

export interface DrawnPerson {
  node: GraphNode;
  radius: number;
  view: Position | null;
}

/** Draws a person's view, or a dot while they have none. */
function drawPerson(cx: CanvasRenderingContext2D, view: Position | null, at: Point, radius: number): void {
  if (view !== null) return drawView(cx, view, at, radius, token("background"));
  cx.fillStyle = token("tick");
  cx.beginPath();
  cx.arc(at.x, at.y, 2.5, 0, Math.PI * 2);
  cx.fill();
}

/** Draws everybody's view. */
export function drawPeople(cx: CanvasRenderingContext2D, people: readonly DrawnPerson[], frame: Frame): void {
  for (const { node, view, radius } of people) drawPerson(cx, view, onCanvas(node, frame), radius);
}

/** The names of the segments, each at its place on a canvas whose people are in `frame`. */
export interface PlacedNames {
  names: (Point & { text: string })[];
  frame: Frame;
}

function useNameFont(cx: CanvasRenderingContext2D): void {
  cx.font = canvasFont(11, 500);
  cx.textAlign = "center";
  cx.textBaseline = "alphabetic";
}

/** Finds a place for the name of each segment beside its people. */
export function findNamePlaces(cx: CanvasRenderingContext2D, segments: Graph["segments"], marks: readonly Mark[], frame: Frame, size: Size): PlacedNames {
  useNameFont(cx);
  const names = segments.map(({ id, name }) => {
    const text = shortName(name);
    return { group: id, text, width: cx.measureText(text).width };
  });
  return { names: placeNames(names, marks, size), frame };
}

/** Draws the names of the segments, moved along with the people where the frame is another by now. */
export function drawNames(cx: CanvasRenderingContext2D, { names, frame }: PlacedNames, now: Frame): void {
  useNameFont(cx);
  for (const { text, ...place } of names) {
    const { x, y } = follow(place, frame, now);
    cx.strokeStyle = token("background");
    cx.lineWidth = 4;
    cx.lineJoin = "round";
    cx.strokeText(text, x, y);
    cx.fillStyle = token("muted-foreground");
    cx.fillText(text, x, y);
  }
}

/** Draws a ring around someone: a heavy one when they are selected, a light one under the pointer. */
export function drawRing(cx: CanvasRenderingContext2D, at: Point, radius: number, kind: "selected" | "hovered"): void {
  cx.strokeStyle = token(kind === "selected" ? "foreground" : "subtle-foreground");
  cx.lineWidth = kind === "selected" ? 2 : 1;
  cx.beginPath();
  cx.arc(at.x, at.y, radius * MARK_REACH + 4, 0, Math.PI * 2);
  cx.stroke();
}

/** Draws a line of a kind as the legend shows it. */
export function drawSample(cx: CanvasRenderingContext2D, kind: LineKind, a: Point, b: Point): void {
  useLine(cx, kind);
  cx.beginPath();
  cx.moveTo(a.x, a.y);
  cx.lineTo(b.x, b.y);
  cx.stroke();
  if (kind !== "follow") drawHead(cx, kind, a, b);
}
