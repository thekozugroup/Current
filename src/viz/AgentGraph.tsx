import { Canvas, computed, PanResponder, signal, Text, token, View, type CanvasRenderingContext2D } from "nsh";
import type { Graph, GraphFrame, GraphNode, Interaction, InteractionKind } from "../api/types";
import { focusRingInside } from "../ui/styles";
import { type Position, positionNames, positionOf } from "./format";
import {
  clustersOf,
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
import { bandColor, drawUnclear } from "./marks";

/** Above this many people all follow lines at once say nothing, so they wait for a selected person. */
const FOLLOWS_LIMIT = 120;
/** The names key events have for the arrows. `captureKeys` has names of its own. */
const arrows: Record<string, Direction> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };
/** How far from a node the pointer still means it. */
const REACH = 14;

/** Draws a person's view: a filled circle, a hollow ring, a filled diamond, or a question mark without a clear view. */
export function drawPerson(cx: CanvasRenderingContext2D, band: Position | null, { x, y }: Point, radius: number): void {
  if (band === null) {
    cx.fillStyle = token("tick");
    cx.beginPath();
    cx.arc(x, y, 2.5, 0, Math.PI * 2);
    cx.fill();
    return;
  }
  if (band === "unclear") {
    cx.fillStyle = token("background");
    cx.beginPath();
    cx.arc(x, y, radius + 1.5, 0, Math.PI * 2);
    cx.fill();
    return drawUnclear(cx, x, y + 0.5, Math.max(12, radius * 2.2));
  }
  // The background's colour around each node keeps it apart from lines and neighbours.
  cx.strokeStyle = token("background");
  cx.lineWidth = 3;
  cx.beginPath();
  if (band === "oppose") {
    const reach = radius * 1.2;
    cx.moveTo(x, y - reach);
    cx.lineTo(x + reach, y);
    cx.lineTo(x, y + reach);
    cx.lineTo(x - reach, y);
    cx.closePath();
  } else {
    cx.arc(x, y, radius, 0, Math.PI * 2);
  }
  cx.stroke();
  cx.fillStyle = band === "neutral" ? token("background") : bandColor(band);
  cx.fill();
  if (band !== "neutral") return;
  cx.strokeStyle = bandColor("neutral");
  cx.lineWidth = 2;
  cx.beginPath();
  cx.arc(x, y, radius - 1, 0, Math.PI * 2);
  cx.stroke();
}

const actionColor = (kind: InteractionKind): string =>
  ({ reply: token("subtle-foreground"), agree: token("data-support"), disagree: token("data-oppose") })[kind];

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

  const nodes = computed(() => new Map(props.graph.layout.map((node) => [node.agentId, node])));
  const agents = computed(() => new Map(props.graph.agents.map((agent) => [agent.id, agent])));
  const stances = computed(() => new Map((props.frame?.states ?? []).map((state) => [state.agentId, state.stance])));
  const radii = computed(() => radiusScale(props.graph.layout));
  const clusters = computed(() => clustersOf(props.graph.layout, (id) => agents().get(id)?.segmentId ?? null));
  const place = () => frameOf(size(), view());
  const crowded = () => props.graph.agents.length > FOLLOWS_LIMIT;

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
    const next = from ? neighbour(props.graph.layout, from, direction) : props.graph.layout[0];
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
        hovered.set(nodeAt(props.graph.layout, place(), position, REACH)?.agentId ?? null)
      }
      onMouseLeave={() => hovered.set(null)}
      onWheel={(e) => {
        const unit = e.deltaMode === "lines" ? 16 : 1;
        zoom(Math.min(1.5, Math.max(0.67, Math.exp(-e.delta.y * unit * 0.004))), e.position);
      }}
      onPress={(e) => {
        if (dragged) return;
        if ((e.clickCount ?? 1) === 2) view.set(fitted);
        else props.onSelect(nodeAt(props.graph.layout, place(), e.position, REACH)?.agentId ?? null);
      }}
      {...drag.panHandlers}
    >
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          if (crowded()) return;
          const frame = place();
          cx.strokeStyle = token("border");
          cx.lineWidth = 1;
          // Many lines over each other would turn into a surface.
          cx.globalAlpha = Math.min(1, Math.max(0.35, 260 / props.graph.follows.length));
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
          cx.strokeStyle = token("track");
          cx.lineWidth = 1;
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
          cx.lineWidth = 1.75;
          for (const kind of ["reply", "agree", "disagree"] as const) {
            cx.strokeStyle = actionColor(kind);
            cx.setLineDash(kind === "disagree" ? [5, 4] : []);
            cx.beginPath();
            for (const action of interactions) {
              if (action.kind === kind) lineBetween(cx, action.fromId, action.toId, frame);
            }
            cx.stroke();
          }
          cx.setLineDash([]);
          // A head at the middle of the line points to the author, clear of both ends.
          for (const action of interactions) {
            const from = nodes().get(action.fromId);
            const to = nodes().get(action.toId);
            if (!from || !to) continue;
            const a = onCanvas(from, frame);
            const b = onCanvas(to, frame);
            const angle = Math.atan2(b.y - a.y, b.x - a.x);
            const tip = { x: a.x + (b.x - a.x) * 0.55, y: a.y + (b.y - a.y) * 0.55 };
            cx.fillStyle = actionColor(action.kind);
            cx.beginPath();
            cx.moveTo(tip.x + Math.cos(angle) * 4, tip.y + Math.sin(angle) * 4);
            cx.lineTo(tip.x + Math.cos(angle + 2.4) * 4.5, tip.y + Math.sin(angle + 2.4) * 4.5);
            cx.lineTo(tip.x + Math.cos(angle - 2.4) * 4.5, tip.y + Math.sin(angle - 2.4) * 4.5);
            cx.closePath();
            cx.fill();
          }
        }}
      />
      <Canvas
        class="absolute inset-0"
        style={{ pointerEvents: "none" }}
        draw={(cx) => {
          const frame = place();
          const radius = radii();
          for (const node of props.graph.layout) {
            drawPerson(cx, bandFor(node.agentId), onCanvas(node, frame), radius(node.followers));
          }
          cx.font = "500 11px system-ui";
          cx.textAlign = "center";
          cx.textBaseline = "alphabetic";
          const names = placeNames(
            props.graph.segments.flatMap(({ id, name }) => {
              const cluster = clusters().get(id);
              if (!cluster) return [];
              const top = onCanvas({ x: cluster.x, y: cluster.top }, frame);
              const bottom = onCanvas({ x: cluster.x, y: cluster.bottom }, frame);
              const text = shortName(name);
              return [{ text, width: cx.measureText(text).width, x: top.x, top: top.y - 14, bottom: bottom.y + 22 }];
            }),
            size().width,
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

/** What the shapes and lines of the graph mean. */
export function GraphLegend(props: { crowded: boolean; unclear: boolean }) {
  const lines: { kind: InteractionKind; name: string }[] = [
    { kind: "reply", name: "Replies to" },
    { kind: "agree", name: "Agrees with" },
    { kind: "disagree", name: "Disagrees with" },
  ];
  // Most runs have nobody without a clear view, and a mark for nobody would only raise a question.
  const positions = (): Position[] => ["support", "neutral", "oppose", ...(props.unclear ? ["unclear" as const] : [])];
  return (
    <View class="flex-row flex-wrap gap-x-3 gap-y-1" style={{ pointerEvents: "none" }}>
      <Each of={positions()} key={(band) => band}>
        {(band) => (
          <View class="flex-row items-center gap-1.5">
            <Canvas
              accessibilityElementsHidden
              style={{ width: 12, height: 12 }}
              draw={(cx) => drawPerson(cx, band(), { x: 6, y: 6 }, 4.5)}
            />
            <Text class="text-xs text-muted-foreground">{positionNames[band()]}</Text>
          </View>
        )}
      </Each>
      <Each of={lines} key={(line) => line.kind}>
        {(line) => (
          <View class="flex-row items-center gap-1.5">
            <Canvas
              accessibilityElementsHidden
              style={{ width: 18, height: 12 }}
              draw={(cx) => {
                cx.strokeStyle = actionColor(line().kind);
                cx.lineWidth = 1.75;
                cx.setLineDash(line().kind === "disagree" ? [5, 4] : []);
                cx.beginPath();
                cx.moveTo(0, 6);
                cx.lineTo(18, 6);
                cx.stroke();
              }}
            />
            <Text class="text-xs text-muted-foreground">{line().name}</Text>
          </View>
        )}
      </Each>
      <Text class="text-xs text-muted-foreground">Size: followers</Text>
      <If when={props.crowded}>
        <Text class="text-xs text-muted-foreground">Select a person to see who they follow</Text>
      </If>
    </View>
  );
}
