import { Text, View, type JSX } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { Bar } from "../../../viz/marks";
import type { RunStore } from "../run-store";
import type { Widget } from "./layout";
import { isMissing, readingOf } from "./readings";
import { Cut } from "../../../viz/Cut";

/** What a widget draws from. `room` is what is left for it under the title. */
export interface FaceProps {
  widget: Widget;
  simulation: Simulation;
  results: Results;
  run: RunStore;
  room: { width: number; height: number };
}

/** The space inside a widget's edge, the height of its title and the space under it. */
export const PADDING = 16;
export const TITLE_HEIGHT = 15;
export const TITLE_GAP = 8;
/** How wide the figure's column of a medium widget is. */
const FIGURE_COLUMN = 124;
const COLUMN_GAP = 20;

/** The one line under a list or a chart. */
export function Foot(props: { children: string }) {
  return (
    <Cut class="text-[12px] leading-[15px] tabular-nums text-muted-foreground">{props.children}</Cut>
  );
}

/** Why there is nothing, in place of the figure. */
export function Nothing(props: { children: string }) {
  return (
    <View class="flex-1 justify-end">
      <Cut class="text-sm leading-[18px] text-muted-foreground" lines={6}>{props.children}</Cut>
    </View>
  );
}

/** One figure at the top and what it says at the bottom, so that figures and words line up along a row of widgets. */
export function FigureFace(props: Pick<FaceProps, "widget" | "simulation" | "run"> & { results: Results | null }) {
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const shown = () => {
    const now = reading();
    return isMissing(now) ? null : now;
  };
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : "";
  };
  return (
    <If when={shown() !== null} else={<Nothing>{missing()}</Nothing>}>
      <View class="flex-1 justify-between">
        <Text
          class="text-[32px] font-semibold leading-[36px] tabular-nums text-foreground"
          adjustsFontSizeToFit
          style={{ numberOfLines: 1 }}
        >
          {shown()!.figure}
          <If when={!!shown()!.unit}>
            <Text class="text-sm font-normal text-muted-foreground">{` ${shown()!.unit}`}</Text>
          </If>
        </Text>
        <View class="gap-0.5">
          <If when={shown()!.meaning !== ""}>
            <Cut class="text-sm font-medium leading-4 tabular-nums text-foreground" lines={2}>{shown()!.meaning}</Cut>
          </If>
          <If when={shown()!.note !== ""}>
            <Cut
              class="text-[12px] leading-[15px] tabular-nums text-muted-foreground" lines={shown()!.meaning === "" ? 4 : 2}>{shown()!.note}</Cut>
          </If>
        </View>
      </View>
    </If>
  );
}

/** The figure at the left as in the small widget, and what it is made of at the right. */
export function SplitFace(props: FaceProps & { children: (room: FaceProps["room"]) => JSX.Element }) {
  const missing = () => isMissing(readingOf(props.widget, props.simulation, props.results));
  const room = () => ({ width: props.room.width - FIGURE_COLUMN - COLUMN_GAP, height: props.room.height });
  return (
    <View class="flex-1 flex-row" style={{ gap: COLUMN_GAP }}>
      <View style={missing() ? { flexGrow: 1, flexBasis: 0 } : { width: FIGURE_COLUMN }}>
        <FigureFace widget={props.widget} simulation={props.simulation} results={props.results} run={props.run} />
      </View>
      <If when={!missing()}>
        <View class="min-w-0 flex-1 justify-end">{props.children(room())}</View>
      </If>
    </View>
  );
}

export interface ShareItem {
  name: string;
  share: number;
  value: string;
}

const TALL_ROW = 27;
const LOW_ROW = 16;
const TALL_GAP = 9;
const LOW_GAP = 5;
const REST_LINE = 15;

/** How many rows of `row` points, `gap` apart, fit into `height`. */
const fitting = (height: number, row: number, gap: number): number => Math.max(1, Math.floor((height + gap) / (row + gap)));

/** Shares as bars: each under its name when there is room for it, else beside it. Says how many did not fit. */
export function ShareList(props: { items: ShareItem[]; height: number; limit?: number }) {
  const plan = () => {
    const wanted = Math.min(props.limit ?? Infinity, props.items.length);
    // A list that is cut on purpose is longer than what is wanted of it.
    const rest = props.items.length > wanted;
    const height = props.height - (rest ? REST_LINE + LOW_GAP : 0);
    if (fitting(height, TALL_ROW, TALL_GAP) >= wanted) return { tall: true, count: wanted };
    if (fitting(height, LOW_ROW, LOW_GAP) >= wanted) return { tall: false, count: wanted };
    return { tall: false, count: fitting(props.height - REST_LINE - LOW_GAP, LOW_ROW, LOW_GAP) };
  };
  const items = () => props.items.slice(0, plan().count);
  // One width for all values, so that the bars of a list start at one line.
  const valueWidth = () => Math.max(30, ...items().map(({ value }) => Math.ceil(value.length * 6.8)));
  const rest = () => props.items.length - plan().count;
  return (
    <View style={{ gap: plan().tall ? TALL_GAP : LOW_GAP }}>
      <Each of={items()} key={(item) => item.name}>
        {(item) => (
          <If
            when={plan().tall}
            else={
              <View class="h-4 flex-row items-center gap-2.5">
                <Cut class="min-w-0 flex-1 text-sm text-foreground">{item().name}</Cut>
                <Bar share={item().share} class="w-14" />
                <Text class="text-right text-[12px] leading-4 tabular-nums text-muted-foreground" style={{ width: valueWidth(), numberOfLines: 1 }}>
                  {item().value}
                </Text>
              </View>
            }
          >
            <View class="gap-[5px]">
              <View class="flex-row items-baseline gap-3">
                <Cut class="min-w-0 flex-1 text-sm text-foreground">{item().name}</Cut>
                <Text class="text-[12px] leading-4 tabular-nums text-muted-foreground">{item().value}</Text>
              </View>
              <Bar share={item().share} class="self-stretch" />
            </View>
          </If>
        )}
      </Each>
      <If when={rest() > 0}>
        <Foot>{`and ${rest()} more`}</Foot>
      </If>
    </View>
  );
}
