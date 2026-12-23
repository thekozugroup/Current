import { Canvas, Text, View } from "nsh";
import { type Position, positionNames } from "./format";
import { drawSample, type LineKind, lineName } from "./graph-drawing";
import { BandMark } from "./marks";

/** How long a line in the legend is. */
const SAMPLE = 24;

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
              draw={(cx) => drawSample(cx, kind(), { x: 0, y: 6 }, { x: SAMPLE, y: 6 })}
            />
            <Text class="text-xs text-muted-foreground">{lineName(kind())}</Text>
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
