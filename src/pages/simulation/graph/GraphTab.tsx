import { computed, signal, Text, View } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { AgentGraph } from "../../../viz/AgentGraph";
import { endedEarly, type Position, positionOf } from "../../../viz/format";
import { linesShown, showsFollows } from "../../../viz/graph-drawing";
import { differInSize } from "../../../viz/graph-geometry";
import { GraphLegend } from "../../../viz/GraphLegend";
import type { Graph, GraphFrame } from "../../../api/types";
import type { Focusable } from "../../../ui";
import { inputsOpen } from "../../../state/preferences";
import type { RunStore } from "../run-store";
import { Inspector } from "./Inspector";
import { InputsOutputs } from "./InputsOutputs";
import { Scrubber } from "./Scrubber";

/** In a lower pane the inputs start collapsed, so the graph has room. */
const LOW_PANE = 660;
const INSPECTOR = { initial: 320, min: 280, max: 400 };
const inspectorWidth = signal(INSPECTOR.initial);

const positions: Position[] = ["support", "neutral", "oppose", "unclear"];

/** The legend over the people. It keeps the height it needed most, so that they stay where they are from round to round. */
function Legend(props: { graph: Graph; frame: GraphFrame | null; person: string | null }) {
  const place = signal({ width: 0, height: 0 }, { equals: (a, b) => a.width === b.width && a.height === b.height });
  const present = computed(() => new Set((props.frame?.states ?? []).map(({ stance }) => positionOf(stance))));
  return (
    <View class="px-6 pt-3">
      <View style={{ minHeight: place().height }}>
        <View
          onLayout={({ bounds: { size } }) =>
            place.set({ width: size.width, height: size.width === place().width ? Math.max(size.height, place().height) : size.height })
          }
        >
          <GraphLegend
            positions={positions.filter((position) => present().has(position))}
            waiting={(props.frame?.states.length ?? 0) < props.graph.agents.length}
            lines={linesShown(props.graph, props.frame, props.person)}
            selected={props.person !== null}
            sizes={differInSize(props.graph.layout)}
            hidesFollows={!showsFollows(props.graph, props.frame) && props.person === null}
          />
        </View>
      </View>
    </View>
  );
}

/** How the result came about: the inputs, the outputs, and the people reacting to each other. */
export function GraphTab(props: { run: RunStore }) {
  props.run.needGraph();
  const height = signal(0);
  let graphView: Focusable | undefined;
  const run = () => props.run;
  const graph = () => run().graph();
  /** The graph once there are people in it. */
  const peopled = () => {
    const now = graph();
    return now && now.agents.length > 0 ? now : null;
  };
  const frames = () => graph()?.frames ?? [];
  const frame = () => frames()[run().frame()] ?? null;
  const open = () => inputsOpen.get() ?? height() >= LOW_PANE;
  // The lists follow the run by round and phase, as the store reads the graph again at each.
  const version = computed(() => {
    const progress = run().simulation()?.progress;
    return `${frames().length}/${progress?.phase}/${progress?.round}`;
  });
  const waiting = () => {
    const error = run().error();
    if (error) return error.message;
    const simulation = run().simulation();
    if (graph() === null || !simulation) return "";
    return endedEarly(simulation.status)
      ? "The run ended before the people were created."
      : "The graph appears when the people are created.";
  };
  return (
    <View class="flex-1" onLayout={({ bounds }) => height.set(bounds.size.height)}>
      <If when={height() > 0 ? run().simulation() : null}>
        {(simulation) => (
          <InputsOutputs simulation={simulation()} results={run().results()} open={open()} onOpenChange={inputsOpen.set} />
        )}
      </If>
      <If
        when={peopled()}
        else={
          <View class="flex-1 items-center justify-center p-8">
            <Text class="text-center text-sm text-muted-foreground">{waiting()}</Text>
          </View>
        }
      >
        {(shown) => (
          <>
            <View class="min-h-0 flex-1">
              <ResizablePanelGroup handleClass="bg-border group-focus-visible:w-0.5 group-focus-visible:bg-ring" handleAccessibilityLabel="Resize the inspector">
                <ResizablePanel minSize={240}>
                  <View class="flex-1">
                    <Legend graph={shown()} frame={frame()} person={run().person()} />
                    <AgentGraph
                      ref={(view) => (graphView = view)}
                      graph={shown()}
                      frame={frame()}
                      selected={run().person()}
                      onSelect={run().selectPerson}
                    />
                  </View>
                </ResizablePanel>
                <If when={frames().length > 0}>
                  <ResizablePanel
                    size={inspectorWidth()}
                    minSize={INSPECTOR.min}
                    maxSize={INSPECTOR.max}
                    fixed
                    onResize={({ size }) => inspectorWidth.set(size)}
                  >
                    <Inspector run={run()} graph={shown()} results={run().results()} version={version()} onLeave={() => graphView?.focus()} />
                  </ResizablePanel>
                </If>
              </ResizablePanelGroup>
            </View>
            <If when={frames().length > 0}>
              <Scrubber frames={frames()} frame={run().frame()} onSelect={run().selectFrame} />
            </If>
          </>
        )}
      </If>
    </View>
  );
}
