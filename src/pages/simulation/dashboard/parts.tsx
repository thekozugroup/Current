import { Text, View, type JSX } from "nsh";
import type { OpinionPoint, Results, Simulation } from "../../../api/types";
import { captionText } from "../../../ui";
import { Cut, textWidth } from "../../../viz/Cut";
import { pointName, type Position } from "../../../viz/format";
import { Caution, hasLeftOut, LeftOutLine } from "../../../viz/LeftOut";
import { Bar, BandMark } from "../../../viz/marks";
import { BAR_WIDTH, ROW_GAP, type RowForm, type RowPlan } from "../../../viz/share-rows";
import type { RunStore } from "../run-store";
import type { Widget } from "./layout";
import { isMissing, nobodyClear, readingOf } from "./readings";

/** What a widget draws from. `room` is what is left for it under the title. */
export interface FaceProps {
  widget: Widget;
  simulation: Simulation;
  results: Results;
  run: RunStore;
  room: { width: number; height: number };
  /** How much lower its figure stands, to be level with one in the same row whose title is longer. */
  drop: number;
}

/** The space inside a widget's edge, the height of its title and the space under it. */
export const PADDING = 16;
export const TITLE_HEIGHT = 15;
export const TITLE_GAP = 8;
/** How wide the figure's column of a medium widget is. */
const FIGURE_COLUMN = 140;
const COLUMN_GAP = 20;

const FIGURE_SIZE = 32;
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
export function FigureFace(props: Pick<FaceProps, "widget" | "simulation" | "run" | "drop"> & { results: Results | null; width: number }) {
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const shown = () => {
    const now = reading();
    if (isMissing(now)) return null;
    // Figures have one size, so a count without room beside its figure goes under it.
    const wide = now.countUnit && textWidth(now.figure, FIGURE_SIZE) + textWidth(now.unit!, 13) + 4 > props.width;
    return wide ? { ...now, unit: undefined, note: [now.note, now.unit].filter(Boolean).join(", ") } : now;
  };
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : "";
  };
  /** Whether to be careful with this in particular. When nobody answered anything, the page has said so. */
  const doubt = () => !!reading().responses?.inDoubt && !(props.results && nobodyClear(props.results));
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
    const room = lines().note > 1 ? props.width * 1.8 : props.width;
    return shortNote && textWidth(whole, 12) * 1.08 > room ? shortNote : whole;
  };
  return (
    <If when={shown() !== null} else={<Nothing caution={doubt() ? "No result" : undefined}>{missing()}</Nothing>}>
      <View class="flex-1 justify-between" style={{ paddingTop: props.drop }}>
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
          drop={props.drop}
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
  const low = () => props.form === "low" || props.form === "lowWrapped";
  const wrapped = () => props.form === "wrapped" || props.form === "folded" || props.form === "lowWrapped";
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
  const own = () => props.form === "stacked" || props.form === "folded";
  const oneLine = () => low() || props.form === "bare" || props.form === "wrapped";
  return (
    <View class={own() ? "gap-0.5" : "gap-1.5"}>
      <View class={`${wrapped() ? "min-h-4 items-start" : "h-4 items-center"} flex-row gap-2.5`}>
        {name()}
        <If when={low()}>
          <View class="h-4 flex-row items-center" style={{ width: BAR_WIDTH }}>
            <Bar share={props.item.share} />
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

/** What of an item a plan of rows needs. */
export const textOf = ({ name, value, mark }: ShareItem) => ({ name, value, marked: !!mark });

/** Shares as rows, laid out by `plan`. Says how many did not fit, unless `restElsewhere` says that another line does. */
export function ShareList(props: { items: ShareItem[]; plan: RowPlan; restElsewhere?: boolean }) {
  return (
    <View style={{ gap: ROW_GAP }}>
      <Each of={props.items.slice(0, props.plan.forms.length)} key={(item) => item.name}>
        {(item, index) => <ShareRow item={item()} form={props.plan.forms[index()]} valueWidth={props.plan.valueWidth} />}
      </Each>
      <If when={props.plan.rest > 0 && !props.restElsewhere}>
        <Foot>{`and ${props.plan.rest} more`}</Foot>
      </If>
    </View>
  );
}
