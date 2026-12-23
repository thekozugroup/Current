import { Canvas, computed, PanResponder, signal, Text, token, View, type CanvasRenderingContext2D } from "nsh";
import type { Graph, GraphFrame, GraphNode, Interaction, InteractionKind } from "../api/types";
import { focusRingInside } from "../ui/styles";
import { type Position, positionNames, positionOf } from "./format";
import {
  arrange,
  fitted,
  frameOf,
  neighbour,
  nodeAt,
  onCanvas,
  placeNames,
  radiusScale,
  shortName,
  zoomAround,
  type Direction,
  type Frame,
  type Point,
  type Size,
} from "./graph-geometry";
import { BandMark, canvasFont, drawView } from "./marks";

/** Above this many people all follow lines at once say nothing, so they wait for a selected person. */
const FOLLOWS_LIMIT = 120;
/** The names key events have for the arrows. `captureKeys` has names of its own. */
const arrows: Record<string, Direction> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };
/** How far from a node the pointer still means it. */
const REACH = 14;
/** How long a line in the legend is. */
const SAMPLE = 24;

/** Draws a person's view, or a dot while they have none. */
function drawPerson(cx: CanvasRenderingContext2D, view: Position | null, at: Point, radius: number): void {
  if (view !== null) return drawView(cx, view, at, radius, token("background"));
  cx.fillStyle = token("tick");
  cx.beginPath();
  cx.arc(at.x, at.y, 2.5, 0, Math.PI * 2);
  cx.fill();
}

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

const isCrowded = (graph: Graph): boolean => graph.agents.length > FOLLOWS_LIMIT;

/** The kinds of line on screen: a frame without replies has none to explain. */
export function linesShown(graph: Graph, frame: GraphFrame | null, selected: string | null): LineKind[] {
  const follows = isCrowded(graph)
    ? selected !== null && graph.follows.some(({ followerId, followeeId }) => followerId === selected || followeeId === selected)
    : graph.follows.length > 0;
  return lineOrder.filter((kind) =>
    kind === "follow" ? follows : (frame?.interactions ?? []).some((action) => action.kind === kind),
  );
}

/** The people of a simulation at one point of its run: who follows whom, and what they did to each other. */
export function AgentGraph(props: {
  graph: Graph;
  frame: GraphFrame | null;
  selected: string | null;
  onSelect: (agentId: string | null) => void;
}) {
  const size = signal<Size>({ width: 0, height: 0 });
  const view = signal(fitted);
  const hovered = signal<string | null>(null);

  const radii = computed(() => radiusScale(props.graph.layout));
  const layout = computed(() => arrange(props.graph.layout, size(), radii()));
  const nodes = computed(() => new Map(layout().map((node) => [node.agentId, node])));
  const agents = computed(() => new Map(props.graph.agents.map((agent) => [agent.id, agent])));
  const stances = computed(() => new Map((props.frame?.states ?? []).map((state) => [state.agentId, state.stance])));
  const place = () => frameOf(size(), view());

  const bandFor = (agentId: string): Position | null => {
    const stance = stances().get(agentId);
    return stance === undefined ? null : positionOf(stance);
  };
  const lineBetween = (cx: CanvasRenderingContext2D, from: string, to: string, frame: Frame): void => {
    const a = nodes().get(from);
    const b = nodes().get(to);
    if (!a || !b) return;
    const start = onCanvas(a, frame);
    const end = onCanvas(b, frame);
    cx.moveTo(start.x, start.y);
    cx.lineTo(end.x, end.y);
  };

  const move = (direction: Direction): void => {
    const from = props.selected === null ? undefined : nodes().get(props.selected);
    const next = from ? neighbour(layout(), from, direction, place().width / place().height) : layout()[0];
    if (next) props.onSelect(next.agentId);
  };
  const zoom = (factor: number, at?: Point): void =>
    view.set(zoomAround(view(), size(), at ?? { x: size().width / 2, y: size().height / 2 }, factor));

  let dragFrom: Point = fitted;
  let dragged = false;
  const drag = PanResponder.create({
    onMoveShouldSetPanResponder: (_, gesture) => Math.hypot(gesture.dx, gesture.dy) > 4,
    onPanResponderGrant: () => {
      dragFrom = { x: view().x, y: view().y };
      dragged = true;
      hovered.set(null);
    },
    onPanResponderMove: (_, gesture) =>
      view.set({ scale: view().scale, x: dragFrom.x + gesture.dx, y: dragFrom.y + gesture.dy }),
    onPanResponderRelease: () => setTimeout(() => (dragged = false), 0),
  });

  const hint = () => {
    const agent = agents().get(hovered() ?? "");
    const node = nodes().get(hovered() ?? "");
    if (!agent || !node) return null;
    const band = bandFor(agent.id);
    const at = onCanvas(node, place());
    const segment = props.graph.segments.find((one) => one.id === agent.segmentId)?.name;
    const detail = [agent.occupation, segment, band === null ? "No view yet" : positionNames[band]].filter(Boolean).join(" · ");
    return { name: agent.name, detail, at };
  };

  return (
    <View
      role="group"
      accessibilityLabel={`Graph of ${props.graph.agents.length} people. Arrow keys move between them. The People list holds the same.`}
      testID="agent-graph"
      focusable
      captureKeys={["left", "right", "up", "down", "escape", "=", "-", "0"]}
      class={`flex-1 overflow-hidden ${focusRingInside}`}
      onLayout={({ bounds }) => size.set({ width: bounds.size.width, height: bounds.size.height })}
      onKeyDown={({ key }) => {
        if (key in arrows) move(arrows[key]);
        if (key === "Escape") props.onSelect(null);
        if (key === "=" || key === "+") zoom(1.25);
        if (key === "-") zoom(0.8);
        if (key === "0") view.set(fitted);
      }}
      onMouseMove={({ position }) =>
        hovered.set(nodeAt(layout(), place(), position, REACH)?.agentId ?? null)
      }
      onMouseLeave={() => hovered.set(null)}
      onWheel={(e) => {
        const unit = e.deltaMode === "lines" ? 16 : 1;
        zoom(Math.min(1.5, Math.max(0.67, Math.exp(-e.delta.y * unit * 0.004))), e.position);
      }}
      onPress={(e) => {
        if (dragged) return;
        if ((e.clickCount ?? 1) === 2) view.set(fitted);
        else props.onSelect(nodeAt(layout(), place(), e.position, REACH)?.agentId ?? null);
      }}
      {...drag.panHandlers}
    >
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          if (isCrowded(props.graph)) return;
          const frame = place();
          useLine(cx, "follow");
          // Many lines over each other would turn into a surface, and those of a selected person stand out.
          cx.globalAlpha = Math.min(0.7, Math.max(0.3, 60 / props.graph.follows.length)) * emphasis("follow", props.selected === null ? null : false).opacity;
          cx.beginPath();
          for (const { followerId, followeeId } of props.graph.follows) lineBetween(cx, followerId, followeeId, frame);
          cx.stroke();
        }}
      />
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          const chosen = props.selected;
          if (chosen === null) return;
          const frame = place();
          useLine(cx, "follow");
          cx.lineWidth = emphasis("follow", true).width;
          cx.beginPath();
          for (const { followerId, followeeId } of props.graph.follows) {
            if (followerId === chosen || followeeId === chosen) lineBetween(cx, followerId, followeeId, frame);
          }
          cx.stroke();
        }}
      />
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          const frame = place();
          const interactions: Interaction[] = props.frame?.interactions ?? [];
          const chosen = props.selected;
          const isOwn = ({ fromId, toId }: Interaction) => (chosen === null ? null : fromId === chosen || toId === chosen);
          // A selected person's own lines go over those of the others.
          for (const own of chosen === null ? [null] : [false, true]) {
            const drawn = interactions.filter((action) => isOwn(action) === own);
            for (const kind of ["reply", "agree", "disagree"] as const) {
              const { width, opacity } = emphasis(kind, own);
              useLine(cx, kind);
              cx.lineWidth = width;
              cx.globalAlpha = opacity;
              cx.beginPath();
              for (const action of drawn) {
                if (action.kind === kind) lineBetween(cx, action.fromId, action.toId, frame);
              }
              cx.stroke();
            }
            cx.setLineDash([]);
            // The arrow points to the author.
            for (const action of drawn) {
              const from = nodes().get(action.fromId);
              const to = nodes().get(action.toId);
              if (from && to) drawHead(cx, action.kind, onCanvas(from, frame), onCanvas(to, frame));
            }
          }
          cx.globalAlpha = 1;
        }}
      />
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          const frame = place();
          const radius = radii();
          const people = layout().map((node) => ({
            agentId: node.agentId,
            ...onCanvas(node, frame),
            radius: radius(node.followers) * 1.2,
            group: agents().get(node.agentId)?.segmentId ?? null,
          }));
          for (const { agentId, x, y, radius: reach } of people) drawPerson(cx, bandFor(agentId), { x, y }, reach / 1.2);
          cx.font = canvasFont(11, 500);
          cx.textAlign = "center";
          cx.textBaseline = "alphabetic";
          const names = placeNames(
            props.graph.segments.map(({ id, name }) => {
              const text = shortName(name);
              return { group: id, text, width: cx.measureText(text).width };
            }),
            people,
            size(),
          );
          for (const { text, x, y } of names) {
            cx.strokeStyle = token("background");
            cx.lineWidth = 4;
            cx.lineJoin = "round";
            cx.strokeText(text, x, y);
            cx.fillStyle = token("muted-foreground");
            cx.fillText(text, x, y);
          }
        }}
      />
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          const ring = (node: GraphNode | undefined, color: string, width: number) => {
            if (!node) return;
            const { x, y } = onCanvas(node, place());
            cx.strokeStyle = color;
            cx.lineWidth = width;
            cx.beginPath();
            cx.arc(x, y, radii()(node.followers) * 1.2 + 4, 0, Math.PI * 2);
            cx.stroke();
          };
          if (hovered() !== props.selected) ring(nodes().get(hovered() ?? ""), token("subtle-foreground"), 1);
          ring(nodes().get(props.selected ?? ""), token("foreground"), 2);
        }}
      />
      <If when={hint() !== null}>
        <View
          class="absolute max-w-[240px] gap-0.5 rounded-(--radius-control) bg-tooltip px-2 py-1.5"
          style={{
            pointerEvents: "none",
            top: Math.max(8, Math.min(hint()!.at.y - 20, size().height - 52)),
            ...(hint()!.at.x > size().width / 2
              ? { right: size().width - hint()!.at.x + 16 }
              : { left: hint()!.at.x + 16 }),
          }}
        >
          <Text class="text-xs font-semibold text-tooltip-foreground">{hint()!.name}</Text>
          <Text class="text-xs text-tooltip-foreground">{hint()!.detail}</Text>
        </View>
      </If>
    </View>
  );
}

/** What the shapes and lines on screen mean. */
export function GraphLegend(props: { lines: LineKind[]; crowded: boolean; unclear: boolean }) {
  // Most runs have nobody without a clear view, and a mark for nobody would only raise a question.
  const positions = (): Position[] => ["support", "neutral", "oppose", ...(props.unclear ? ["unclear" as const] : [])];
  return (
    <View testID="graph-legend" class="flex-row flex-wrap gap-x-3 gap-y-1" style={{ pointerEvents: "none" }}>
      <Each of={positions()} key={(band) => band}>
        {(band) => (
          <View class="flex-row items-center gap-1.5">
            <BandMark band={band()} size={10} />
            <Text class="text-xs text-muted-foreground">{positionNames[band()]}</Text>
          </View>
        )}
      </Each>
      <Each of={props.lines} key={(kind) => kind}>
        {(kind) => (
          <View class="flex-row items-center gap-1.5">
            <Canvas
              accessibilityElementsHidden
              style={{ width: SAMPLE, height: 12 }}
              draw={(cx) => {
                const [a, b] = [{ x: 0, y: 6 }, { x: SAMPLE, y: 6 }];
                useLine(cx, kind());
                cx.beginPath();
                cx.moveTo(a.x, a.y);
                cx.lineTo(b.x, b.y);
                cx.stroke();
                if (kind() !== "follow") drawHead(cx, kind(), a, b);
              }}
            />
            <Text class="text-xs text-muted-foreground">{lineStyles[kind()].name}</Text>
          </View>
        )}
      </Each>
      <Text class="text-xs text-muted-foreground">Larger: more followers</Text>
      <If when={props.crowded}>
        <Text class="text-xs text-muted-foreground">Select a person to see who they follow</Text>
      </If>
    </View>
  );
}
