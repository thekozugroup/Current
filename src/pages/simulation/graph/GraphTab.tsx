import { computed, signal, Text, View } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { AgentGraph } from "../../../viz/AgentGraph";
import { endedEarly } from "../../../viz/format";
import { isCrowded, linesShown } from "../../../viz/graph-drawing";
import { GraphLegend } from "../../../viz/GraphLegend";
import type { RunStore } from "../run-store";
import { bandOpen, setBandOpen } from "./band-open";
import { Inspector } from "./Inspector";
import { InputsOutputs } from "./InputsOutputs";
import { Scrubber } from "./Scrubber";

/** In a lower pane the inputs start collapsed, so the graph has room. */
const LOW_PANE = 660;
const INSPECTOR = { initial: 320, min: 280, max: 400 };
const inspectorWidth = signal(INSPECTOR.initial);

/** How the result came about: the inputs, the outputs, and the people reacting to each other. */
export function GraphTab(props: { run: RunStore }) {
  props.run.needGraph();
  const height = signal(0);
  const run = () => props.run;
  const graph = () => run().graph();
  /** The graph once there are people in it. */
  const peopled = () => {
    const now = graph();
    return now && now.agents.length > 0 ? now : null;
  };
  const frames = () => graph()?.frames ?? [];
  const frame = () => frames()[run().frame()] ?? null;
  const open = () => bandOpen() ?? height() >= LOW_PANE;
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
          <InputsOutputs simulation={simulation()} results={run().results()} open={open()} onOpenChange={setBandOpen} />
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
              <ResizablePanelGroup handleClass="bg-border" handleAccessibilityLabel="Resize the inspector">
                <ResizablePanel minSize={240}>
                  <View class="flex-1">
                    <AgentGraph
                      graph={shown()}
                      frame={frame()}
                      selected={run().person()}
                      onSelect={run().selectPerson}
                    />
                    <View class="absolute left-4 right-4 top-3" style={{ pointerEvents: "none" }}>
                      <GraphLegend
                        lines={linesShown(shown(), frame(), run().person())}
                        crowded={isCrowded(shown()) && run().person() === null}
                        unclear={(frame()?.states ?? []).some(({ stance }) => stance === null)}
                      />
                    </View>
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
                    <Inspector run={run()} graph={shown()} results={run().results()} version={version()} />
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
