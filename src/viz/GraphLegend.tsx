import { Canvas, Text, View } from "nsh";
import { type Position, positionNames } from "./format";
import { drawNoView, drawSample, type LineKind, lineName } from "./graph-drawing";
import { BandMark } from "./marks";

/** How long a line in the legend is. */
const SAMPLE = 24;

/** What the shapes and lines on screen mean: only those that are there, as a mark for nobody raises a question. */
export function GraphLegend(props: {
  positions: Position[];
  /** Whether somebody has no view yet. */
  waiting: boolean;
  lines: LineKind[];
  /** Whether a person is selected. */
  selected: boolean;
  /** Whether marks differ in size. */
  sizes: boolean;
  /** Whether the lines of who follows whom wait for a selected person. */
  hidesFollows: boolean;
}) {
  return (
    <View testID="graph-legend" class="flex-row flex-wrap gap-x-3 gap-y-1">
      <Each of={props.positions} key={(position) => position}>
        {(position) => (
          <View class="flex-row items-center gap-1.5">
            <BandMark band={position()} size={10} />
            <Text class="text-xs text-muted-foreground">{positionNames[position()]}</Text>
          </View>
        )}
      </Each>
      <If when={props.waiting}>
        <View class="flex-row items-center gap-1.5">
          <Canvas accessibilityElementsHidden style={{ width: 10, height: 10 }} draw={(cx) => drawNoView(cx, { x: 5, y: 5 }, 6)} />
          <Text class="text-xs text-muted-foreground">No view yet</Text>
        </View>
      </If>
      <Each of={props.lines} key={(kind) => kind}>
        {(kind) => (
          <View class="flex-row items-center gap-1.5">
            <Canvas
              accessibilityElementsHidden
              style={{ width: SAMPLE, height: 12 }}
              draw={(cx) => drawSample(cx, kind(), { x: 0, y: 6 }, { x: SAMPLE, y: 6 }, props.selected)}
            />
            <Text class="text-xs text-muted-foreground">{lineName(kind())}</Text>
          </View>
        )}
      </Each>
      <If when={props.sizes}>
        <Text class="text-xs text-muted-foreground">Larger: more followers</Text>
      </If>
      <If when={props.hidesFollows}>
        <Text class="text-xs text-muted-foreground">Select a person to see who they follow</Text>
      </If>
    </View>
  );
}
