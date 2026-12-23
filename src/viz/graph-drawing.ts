/** Draws the people of a simulation and the lines between them. Input and state are in `AgentGraph.tsx`. */
import { token, type CanvasRenderingContext2D } from "nsh";
import type { Graph, GraphFrame, GraphNode, Interaction, InteractionKind } from "../api/types";
import type { Position } from "./format";
import { grown } from "../ui/text-size";
import { follow, MARK_REACH, onCanvas, placeNames, shortName, type Frame, type Mark, type Point, type Size } from "./graph-geometry";
import { canvasFont, drawView } from "./marks";

/** Above this many people all follow lines at once say nothing, so they wait for a selected person. */
const FOLLOWS_LIMIT = 120;
export const isCrowded = (graph: Graph): boolean => graph.agents.length > FOLLOWS_LIMIT;
/**
 * Whether everybody's follow lines are on screen: where people did something to each other those lines are what there
 * is to see, and the follow lines wait for a selected person too.
 */
export const showsFollows = (graph: Graph, frame: GraphFrame | null): boolean =>
  !isCrowded(graph) && (frame?.interactions.length ?? 0) === 0;

/** Above this many lines in a round they are thin, or they would cover the people. */
const LINES_LIMIT = 60;
const THIN = 1;

/** The kinds of line between people: who follows whom, and what they did in a round. */
export type LineKind = "follow" | InteractionKind;
/**
 * Who follows whom is the ground the people stand on: a hairline, until it is about a selected person.
 * What was done in a round differs by its line and has an arrow. The colours stay with the views, so a line has none:
 * who agrees with a post against the proposition does not support it.
 */
const lineStyles: Record<LineKind, { name: string; color: "track" | "subtle-foreground"; width: number; dash: number[] }> = {
  follow: { name: "Follows", color: "track", width: 0.5, dash: [] },
  reply: { name: "Replies to", color: "subtle-foreground", width: 1.75, dash: [1.75, 3] },
  agree: { name: "Agrees with", color: "subtle-foreground", width: 1.75, dash: [] },
  disagree: { name: "Disagrees with", color: "subtle-foreground", width: 1.75, dash: [7, 4] },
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
  if (own) return { width: width + 0.75, opacity: 1 };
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
  const isOwn = ({ followerId, followeeId }: Graph["follows"][number]) => followerId === selected || followeeId === selected;
  const follows = showsFollows(graph, frame) ? graph.follows.length > 0 : graph.follows.some(isOwn);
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

/** Every pair of people of whom one follows the other, once: two who follow each other have one line. */
export function followPairs(follows: Graph["follows"]): Graph["follows"] {
  const seen = new Set<string>();
  return follows.filter(({ followerId, followeeId }) => {
    const pair = followerId < followeeId ? `${followerId} ${followeeId}` : `${followeeId} ${followerId}`;
    return !seen.has(pair) && !!seen.add(pair);
  });
}

/** Draws who follows whom, fainter while a person is selected. */
export function drawFollows(cx: CanvasRenderingContext2D, graph: Graph, places: Places, selected: string | null): void {
  useLine(cx, "follow");
  cx.globalAlpha = emphasis("follow", selected === null ? null : false).opacity;
  cx.beginPath();
  for (const { followerId, followeeId } of followPairs(graph.follows)) lineBetween(cx, places, followerId, followeeId);
  cx.stroke();
}

/** The line of a selected person's follows, in full strength. */
function useOwnFollow(cx: CanvasRenderingContext2D): void {
  useLine(cx, "follow");
  cx.strokeStyle = token("subtle-foreground");
  cx.lineWidth = emphasis("follow", true).width;
}

/** Draws who the selected person follows and who follows them. */
export function drawOwnFollows(cx: CanvasRenderingContext2D, graph: Graph, places: Places, selected: string): void {
  useOwnFollow(cx);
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
      cx.lineWidth = interactions.length > LINES_LIMIT && !own ? THIN : width;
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

/** How large the dot of someone without a view is, by the mark they will get: smaller, and still larger than any line. */
const dotOf = (radius: number): number => Math.max(3.5, radius * 0.65);

/** Draws the dot of someone who has no view yet. */
export function drawNoView(cx: CanvasRenderingContext2D, at: Point, radius: number): void {
  cx.beginPath();
  cx.arc(at.x, at.y, dotOf(radius), 0, Math.PI * 2);
  cx.strokeStyle = token("background");
  cx.lineWidth = 3;
  cx.stroke();
  cx.fillStyle = token("mark");
  cx.fill();
}

/** Draws everybody's view, or a dot while they have none. */
export function drawPeople(cx: CanvasRenderingContext2D, people: readonly DrawnPerson[], frame: Frame): void {
  for (const { node, view, radius } of people) {
    const at = onCanvas(node, frame);
    if (view === null) drawNoView(cx, at, radius);
    else drawView(cx, view, at, radius, token("background"));
  }
}

/** The names of the segments, each at its place on a canvas whose people are in `frame`. */
export interface PlacedNames {
  names: (Point & { text: string })[];
  frame: Frame;
}

function useNameFont(cx: CanvasRenderingContext2D): void {
  cx.font = canvasFont(grown(11), 500);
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
    const width = cx.measureText(text).width + 10;
    // On a plate, so that no line runs through it.
    cx.fillStyle = token("background");
    cx.beginPath();
    cx.roundRect(x - width / 2, y - grown(11) - 2, width, grown(11) + 7, 4);
    cx.fill();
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

/** Draws a line of a kind as the legend shows it: those of follows as `own` ones while a person is selected. */
export function drawSample(cx: CanvasRenderingContext2D, kind: LineKind, a: Point, b: Point, own: boolean): void {
  if (own && kind === "follow") useOwnFollow(cx);
  else useLine(cx, kind);
  cx.beginPath();
  cx.moveTo(a.x, a.y);
  cx.lineTo(b.x, b.y);
  cx.stroke();
  if (kind !== "follow") drawHead(cx, kind, a, b);
}
