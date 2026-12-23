import { computed, signal, Text, View } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { AgentGraph, GraphLegend } from "../../../viz/AgentGraph";
import type { RunStore } from "../run-store";
import { bandOpen, setBandOpen } from "./band-open";
import { Inspector } from "./Inspector";
import { InputsOutputs } from "./InputsOutputs";
import { Scrubber } from "./Scrubber";

/** What the graph keeps for itself, with the scrubber, when the inputs above it are long. */
const GRAPH_HEIGHT = 404;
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
  const built = () => (graph()?.agents.length ?? 0) > 0;
  const frames = () => graph()?.frames ?? [];
  const open = () => bandOpen() ?? height() >= LOW_PANE;
  // The lists follow the run by round and phase, as the store reads the graph again at each.
  const version = computed(() => {
    const progress = run().simulation()?.progress;
    return `${frames().length}/${progress?.phase}/${progress?.round}`;
  });
  const waiting = () => {
    if (run().error()) return run().error()!.message;
    if (graph() === null) return "";
    const status = run().simulation()?.status;
    return status === "failed" || status === "cancelled"
      ? "The run ended before the population was built."
      : "The graph appears when the population is built.";
  };
  return (
    <View class="flex-1" onLayout={({ bounds }) => height.set(bounds.size.height)}>
      <If when={run().simulation() !== null && height() > 0}>
        <InputsOutputs
          simulation={run().simulation()!}
          results={run().results()}
          open={open()}
          onOpenChange={setBandOpen}
          maxHeight={Math.max(140, height() - GRAPH_HEIGHT)}
        />
      </If>
      <If
        when={built()}
        else={
          <View class="flex-1 items-center justify-center p-8">
            <Text class="text-center text-sm text-muted-foreground">{waiting()}</Text>
          </View>
        }
      >
        <View class="min-h-0 flex-1">
          <ResizablePanelGroup handleClass="bg-border" handleAccessibilityLabel="Resize the inspector">
            <ResizablePanel minSize={240}>
              <View class="flex-1">
                <AgentGraph
                  graph={graph()!}
                  frame={frames()[run().frame()] ?? null}
                  selected={run().person()}
                  onSelect={run().selectPerson}
                />
                <View class="absolute left-4 right-4 top-3" style={{ pointerEvents: "none" }}>
                  <GraphLegend
                    crowded={graph()!.agents.length > 120 && run().person() === null}
                    unclear={(frames()[run().frame()]?.states ?? []).some(({ stance }) => stance === null)}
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
                <Inspector run={run()} graph={graph()!} results={run().results()} version={version()} />
              </ResizablePanel>
            </If>
          </ResizablePanelGroup>
        </View>
        <If when={frames().length > 0}>
          <Scrubber frames={frames()} frame={run().frame()} onSelect={run().selectFrame} />
        </If>
      </If>
    </View>
  );
}
