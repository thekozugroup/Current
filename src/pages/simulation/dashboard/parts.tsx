import { Text, View, type JSX } from "nsh";
import type { OpinionPoint, Results, Simulation } from "../../../api/types";
import { captionText } from "../../../ui";
import { Cut, textWidth } from "../../../viz/Cut";
import { pointName, type Position } from "../../../viz/format";
import { Caution, hasLeftOut, LeftOutLine } from "../../../viz/LeftOut";
import { Bar, BandMark } from "../../../viz/marks";
import { BAR_WIDTH, planRows, ROW_GAP, type RowForm } from "../../../viz/share-rows";
import type { RunStore } from "../run-store";
import type { Widget } from "./layout";
import { isMissing, readingOf } from "./readings";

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
const FIGURE_COLUMN = 140;
const COLUMN_GAP = 20;

/** The one figure of a widget. */
export const figureText = "text-(length:--text-figure) font-semibold leading-(--leading-figure) tabular-nums text-foreground";
/** The corner of a widget and of what stands in for one. */
export const widgetCorner = "rounded-(--radius-widget)";

/** The one line under a list or a chart. */
export function Foot(props: { children: string }) {
  return <Cut class={`${captionText} tabular-nums text-muted-foreground`}>{props.children}</Cut>;
}

/** The first and the last value of a line over the run, under its ends. */
export function LineEnds(props: { points: OpinionPoint[]; text: (point: OpinionPoint) => string }) {
  return (
    <View class="flex-row justify-between gap-2">
      <Each of={[props.points[0], props.points.at(-1)!]} key={(_, index) => index}>
        {(point, index) => (
          <View class={index() === 0 ? "" : "items-end"}>
            <Text class={`${captionText} font-medium tabular-nums text-foreground`}>{props.text(point())}</Text>
            <Text class={`${captionText} text-muted-foreground`}>{pointName(point())}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** Why there is nothing, in place of the figure. */
export function Nothing(props: { children: string; caution?: string }) {
  return (
    <View class="flex-1 justify-end gap-1.5">
      <If when={!!props.caution}>
        <Caution>{props.caution!}</Caution>
      </If>
      <Cut class="text-sm text-muted-foreground" lines={6}>{props.children}</Cut>
    </View>
  );
}

/** The words under a figure have room for one line of 16 points and two of 15, with 2 points between them. */
const WORDS_HEIGHT = 50;
const WORD_LINES = 3;

/**
 * One figure at the top and what it says at the bottom. Figure, meaning and note have the same place in every widget, so
 * that they line up along a row.
 */
export function FigureFace(props: Pick<FaceProps, "widget" | "simulation" | "run"> & { results: Results | null; width: number }) {
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const shown = () => {
    const now = reading();
    return isMissing(now) ? null : now;
  };
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : "";
  };
  const doubt = () => !!reading().responses?.inDoubt;
  /** How many of the lines the meaning and the note take. Who is missing comes before a long name, and that before a note. */
  const lines = () => {
    const { meaning, note, responses } = shown()!;
    const free = WORD_LINES - (hasLeftOut(responses) ? 1 : 0);
    const long = textWidth(meaning, 13) * 1.02 > props.width;
    const first = meaning === "" ? 0 : Math.min(long ? 2 : 1, free - (note === "" ? 0 : 1));
    return { meaning: first, note: note === "" ? 0 : free - first };
  };
  const note = () => {
    const { note: whole, shortNote } = shown()!;
    // Two lines break between words, so they hold less than twice as much.
    const room = lines().note > 1 ? props.width * 1.7 : props.width;
    return shortNote && textWidth(whole, 12) * 1.08 > room ? shortNote : whole;
  };
  return (
    <If when={shown() !== null} else={<Nothing caution={doubt() ? "No result" : undefined}>{missing()}</Nothing>}>
      <View class="flex-1 justify-between">
        <Text class={figureText} adjustsFontSizeToFit style={{ numberOfLines: 1 }}>
          {shown()!.figure}
          <If when={!!shown()!.unit}>
            <Text class="text-sm font-normal text-muted-foreground">{` ${shown()!.unit}`}</Text>
          </If>
        </Text>
        <View class="gap-0.5" style={{ height: WORDS_HEIGHT }}>
          <If when={lines().meaning > 0}>
            <Cut class="text-sm font-medium tabular-nums text-foreground" lines={lines().meaning}>{shown()!.meaning}</Cut>
          </If>
          <If when={lines().note > 0}>
            <Cut class={`${captionText} tabular-nums text-muted-foreground`} lines={lines().note}>{note()}</Cut>
          </If>
          <LeftOutLine responses={shown()!.responses} form={props.widget.size === "small" ? "count" : "parts"} />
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
        <FigureFace
          widget={props.widget}
          simulation={props.simulation}
          results={props.results}
          run={props.run}
          width={missing() ? props.room.width : FIGURE_COLUMN}
        />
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
  /** Which way its people lean, drawn before the name. */
  mark?: { position: Position; label: string };
}

function ShareRow(props: { item: ShareItem; form: RowForm; valueWidth: number }) {
  const wrapped = () => props.form === "wrapped";
  const name = () => (
    <View class="min-w-0 flex-1 flex-row items-center gap-2">
      <If when={!!props.item.mark}>
        <BandMark band={props.item.mark!.position} label={props.item.mark!.label} />
      </If>
      <Cut class={`min-w-0 flex-1 text-sm text-foreground ${wrapped() ? "leading-4" : ""}`} lines={wrapped() ? 2 : 1}>{props.item.name}</Cut>
    </View>
  );
  const value = () => (
    <Text class={`${captionText} text-right tabular-nums text-muted-foreground`} style={{ width: props.valueWidth, numberOfLines: 1 }}>
      {props.item.value}
    </Text>
  );
  const own = () => props.form === "stacked";
  const oneLine = () => props.form === "low" || props.form === "bare" || wrapped();
  return (
    <View class={own() ? "gap-0.5" : "gap-1.5"}>
      <View class={`${wrapped() ? "min-h-4 items-start" : "h-4 items-center"} flex-row gap-2.5`}>
        {name()}
        <If when={props.form === "low"}>
          <View style={{ width: BAR_WIDTH }}>
            <Bar share={props.item.share} class="self-stretch" />
          </View>
        </If>
        <If when={!own()}>{value()}</If>
      </View>
      <If when={!oneLine()}>
        <View class={`flex-row items-center gap-2.5 ${own() ? "h-4" : ""}`}>
          <Bar share={props.item.share} />
          <If when={own()}>{value()}</If>
        </View>
      </If>
    </View>
  );
}

/** Shares as rows, all of them with a bar or none, as a bar on some would make equal shares look different. Says how many did not fit. */
export function ShareList(props: { items: ShareItem[]; width: number; height: number }) {
  const plan = () =>
    planRows(props.items.map(({ name, value, mark }) => ({ name, value, marked: !!mark })), props.width, props.height);
  return (
    <View style={{ gap: ROW_GAP }}>
      <Each of={props.items.slice(0, plan().forms.length)} key={(item) => item.name}>
        {(item, index) => <ShareRow item={item()} form={plan().forms[index()]} valueWidth={plan().valueWidth} />}
      </Each>
      <If when={plan().rest > 0}>
        <Foot>{`and ${plan().rest} more`}</Foot>
      </If>
    </View>
  );
}
