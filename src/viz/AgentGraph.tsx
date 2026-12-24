import { announce, Canvas, computed, PanResponder, signal, Text, View, type CanvasRenderingContext2D, type ViewRef } from "nsh";
import type { Graph, GraphFrame } from "../api/types";
import { createResting, type Focusable, grown } from "../ui";
import { focusRingInside } from "../ui/styles";
import { type Position, positionNames, positionOf } from "./format";
import {
  drawFollows,
  drawInteractions,
  type DrawnPerson,
  drawNames,
  drawOwnFollows,
  drawPeople,
  drawRing,
  findNamePlaces,
  showsFollows,
  type PlacedNames,
  type Places,
} from "./graph-drawing";
import {
  arrange,
  bringIntoView,
  fitted,
  frameOf,
  type Mark,
  MARK_REACH,
  neighbour,
  nodeAt,
  onCanvas,
  radiusScale,
  sameLayout,
  sameSize,
  zoomAround,
  type Direction,
  type Point,
  type Size,
} from "./graph-geometry";

/** The names key events have for the arrows. `captureKeys` has names of its own. */
const arrows: Record<string, Direction> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };
/** How far from a node the pointer still means it. */
const REACH = 14;

/** One layer of the graph, which leaves the pointer to what is under it. */
function Layer(props: { draw: (cx: CanvasRenderingContext2D) => void }) {
  return <Canvas class="absolute inset-0" style={{ pointerEvents: "none" }} draw={(cx) => props.draw(cx)} />;
}

/** The people of a simulation at one point of its run: who follows whom, and what they did to each other. */
export function AgentGraph(props: {
  graph: Graph;
  frame: GraphFrame | null;
  selected: string | null;
  onSelect: (agentId: string | null) => void;
  /** Takes the focus. */
  ref?: (graph: Focusable) => void;
}) {
  const size = signal<Size>({ width: 0, height: 0 }, { equals: sameSize });
  const view = signal(fitted);
  const hovered = signal<string | null>(null);

  // Marks and names are arranged for the size and the view at rest. Until then they move and stretch with the frame.
  const resting = createResting(computed(() => ({ size: size(), view: view() })));
  const restingSize = computed(() => resting().size, { equals: sameSize });
  const points = computed(() => props.graph.layout, { equals: sameLayout });
  const agents = computed(() => new Map(props.graph.agents.map((agent) => [agent.id, agent])));
  const segmentOf = (agentId: string): string | null => agents().get(agentId)?.segmentId ?? null;
  const radii = computed(() => radiusScale(points()));
  const layout = computed(() => arrange(points(), restingSize(), radii(), segmentOf));
  const nodes = computed(() => new Map(layout().map((node) => [node.agentId, node])));
  const stances = computed(() => new Map((props.frame?.states ?? []).map((state) => [state.agentId, state.stance])));
  const place = () => frameOf(size(), view());

  const bandFor = (agentId: string): Position | null => {
    const stance = stances().get(agentId);
    return stance === undefined ? null : positionOf(stance);
  };
  const places = (): Places => ({ nodes: nodes(), frame: place() });

  /** What there is to say about someone: their name, and what they do, where they belong and what they think. */
  const about = (agentId: string | null): { name: string; detail: string } | null => {
    const agent = agents().get(agentId ?? "");
    if (!agent) return null;
    const view = bandFor(agent.id);
    const segment = props.graph.segments.find((one) => one.id === agent.segmentId)?.name;
    return { name: agent.name, detail: [agent.occupation, segment, view === null ? "No view yet" : positionNames[view]].filter(Boolean).join(" · ") };
  };
  /** Who is selected, for screen readers, which see nothing of the canvas. */
  const spoken = (): string => {
    const person = about(props.selected);
    return person ? `${person.name}, ${person.detail.replaceAll(" · ", ", ")}` : "Nobody selected";
  };
  const say = () => setTimeout(() => announce(spoken()), 0);
  const placeOf = (agentId: string | null): Point | undefined => {
    const node = nodes().get(agentId ?? "");
    return node && onCanvas(node, place());
  };

  const move = (direction: Direction): void => {
    const from = props.selected === null ? undefined : nodes().get(props.selected);
    const next = from ? neighbour(layout(), from, direction, place().width / place().height) : layout()[0];
    if (!next) return;
    view.set(bringIntoView(view(), size(), onCanvas(next, place())));
    props.onSelect(next.agentId);
    say();
  };
  const zoom = (factor: number, at?: Point): void =>
    view.set(zoomAround(view(), size(), at ?? placeOf(props.selected) ?? { x: size().width / 2, y: size().height / 2 }, factor));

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

  const people = () =>
    layout().map((node): DrawnPerson => ({
      node,
      radius: radii()(node.followers),
      view: bandFor(node.agentId),
    }));
  const atRest = computed(() => {
    const frame = frameOf(restingSize(), resting().view);
    const marks = layout().map((node): Mark => ({
      ...onCanvas(node, frame),
      radius: radii()(node.followers) * MARK_REACH,
      group: segmentOf(node.agentId),
    }));
    return { marks, frame, size: restingSize() };
  });
  let named: { at: ReturnType<typeof atRest>; places: PlacedNames } | null = null;
  /** The places of the names, which only a canvas can measure, looked for once for everybody's place at rest. */
  const namePlaces = (cx: CanvasRenderingContext2D): PlacedNames => {
    const at = atRest();
    if (named?.at !== at) named = { at, places: findNamePlaces(cx, props.graph.segments, at.marks, at.frame, at.size) };
    return named.places;
  };
  const ring = (cx: CanvasRenderingContext2D, agentId: string | null, kind: "selected" | "hovered"): void => {
    const node = nodes().get(agentId ?? "");
    if (node) drawRing(cx, onCanvas(node, place()), radii()(node.followers), kind);
  };

  const hint = () => {
    const person = about(hovered());
    const at = placeOf(hovered());
    return person && at ? { ...person, at } : null;
  };

  return (
    <View
      role="group"
      accessibilityLabel={`Graph of ${props.graph.agents.length} people. Arrow keys move between them, Escape selects nobody. Plus and minus zoom, zero shows everyone. The People list holds the same.`}
      accessibilityValue={{ text: spoken() }}
      testID="agent-graph"
      ref={(view: ViewRef) => props.ref?.(view)}
      focusable
      captureKeys={["left", "right", "up", "down", "escape", "=", "-", "0"]}
      class={`flex-1 overflow-hidden ${focusRingInside}`}
      onLayout={({ bounds }) => size.set({ width: bounds.size.width, height: bounds.size.height })}
      onKeyDown={({ key }) => {
        if (key in arrows) move(arrows[key]);
        if (key === "Escape") {
          props.onSelect(null);
          say();
        }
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
      {/* One canvas for each layer, so that only what changed is drawn again. */}
      <Layer
        draw={(cx) => {
          if (showsFollows(props.graph, props.frame)) drawFollows(cx, props.graph, places(), props.selected);
        }}
      />
      <Layer
        draw={(cx) => {
          if (props.selected !== null) drawOwnFollows(cx, props.graph, places(), props.selected);
        }}
      />
      <Layer draw={(cx) => drawInteractions(cx, props.frame?.interactions ?? [], places(), props.selected)} />
      <Layer
        draw={(cx) => {
          drawPeople(cx, people(), place());
          drawNames(cx, namePlaces(cx), place());
        }}
      />
      <Layer
        draw={(cx) => {
          if (hovered() !== props.selected) ring(cx, hovered(), "hovered");
          ring(cx, props.selected, "selected");
        }}
      />
      <If when={hint()}>
        {(person) => (
          <View
            class="absolute max-w-[240px] gap-0.5 rounded-(--radius-control) bg-tooltip px-2 py-1.5"
            style={{
              pointerEvents: "none",
              top: Math.max(8, Math.min(person().at.y - 20, size().height - grown(52))),
              ...(person().at.x > size().width / 2
                ? { right: size().width - person().at.x + 16 }
                : { left: person().at.x + 16 }),
            }}
          >
            <Text class="text-xs font-semibold text-tooltip-foreground">{person().name}</Text>
            <Text class="text-xs text-tooltip-foreground">{person().detail}</Text>
          </View>
        )}
      </If>
    </View>
  );
}
