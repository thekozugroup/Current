import { Text, View, type JSX } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { captionSize, captionText, Cut, grown, safeWidth, textSize, textWidth } from "../../../ui";
import type { Position } from "../../../viz/format";
import { hasLeftOut, type LeftOutForm, LeftOutLine, leftOutWidth } from "../../../viz/LeftOut";
import { Bar, BandMark } from "../../../viz/marks";
import { figureWidth, REST_GAP, ROW_GAP, ROW_SPACE, type RowForm, type RowPlan } from "../../../viz/share-rows";
import type { RunStore } from "../run-store";
import { isMissing, type Reading } from "../words/reading";
import { readingOf } from "../words/readings";
import type { Widget } from "./layout";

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

/** The space inside a widget's edge, the space under its title and the height of a line of that. */
export const PADDING = 16;
export const TITLE_GAP = 8;
export const titleLine = (): number => grown(15);
/** The heights of lines: `captionText`, `text-sm`, the same with `leading-5` for reading, and the figure. */
export const captionLine = (): number => grown(15);
export const textLine = (): number => grown(16);
export const readingLine = (): number => grown(20);
export const figureLine = (): number => grown(36);
/** The figure with its words, over what a large widget has under them. */
export const figureHead = (): number => grown(100);
/** How wide the figure's column of a medium widget is. */
const figureColumn = (): number => grown(140);
const COLUMN_GAP = 20;

const FIGURE_SIZE = 32;
/** The one figure of a widget. */
export const figureText = "text-(length:--text-figure) font-semibold leading-(--leading-figure) tabular-nums text-foreground";
/** The corner of a widget and of what stands in for one. */
export const widgetCorner = "rounded-(--radius-widget)";

/** How many lines a text takes at most, as lines break between words. */
export function linesOf(text: string, width: number): number {
  let lines = 1;
  let line = "";
  for (const word of text.split(" ")) {
    const longer = `${line} ${word}`;
    if (line === "" || safeWidth(longer, textSize()) <= width) line = longer;
    else [lines, line] = [lines + 1, word];
  }
  return lines;
}

/** The least space between a list and what is said under it, more than between its rows, so that it is no row itself. */
export const FOOT_GAP = 10;

/** The one line under a list or a chart. */
export function Foot(props: { children: string }) {
  return <Cut class={`${captionText} tabular-nums text-muted-foreground`}>{props.children}</Cut>;
}

/** Why there is nothing, in place of the figure. */
export function Nothing(props: { children: string }) {
  return (
    <View class="flex-1 justify-end">
      <Cut class="text-sm text-muted-foreground" lines={6}>{props.children}</Cut>
    </View>
  );
}

/** The words under a figure have room for one line of 16 points and two of 15, with 2 points between them. */
const wordsHeight = (): number => grown(50);
const WORD_LINES = 3;
/** The most space between a figure and its words. In a tall widget they would no longer be read together. */
const mostApart = (): number => grown(44);
/** How much of a widget's height a figure with its words takes, `drop` lower than the others. */
const figureHeight = (drop: number): number => figureLine() + mostApart() + wordsHeight() + drop;

/**
 * One figure at the top and what it says under it, at the bottom of all but a tall widget. Figure, meaning and note have the same place in every widget, so
 * that they line up along a row. `width` is for a figure that has not all of the room.
 */
export function FigureFace(props: Omit<FaceProps, "results" | "run"> & { results: Results | null; width?: number }) {
  const width = () => props.width ?? props.room.width;
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const shown = () => {
    const now = reading();
    if (isMissing(now)) return null;
    // Figures have one size, so a count without room beside its figure goes under it.
    const wide = now.countUnit && now.unit && textWidth(now.figure, grown(FIGURE_SIZE)) + textWidth(now.unit, textSize()) + 4 > width();
    if (!wide) return now;
    return { ...now, unit: undefined, note: [now.note, now.unit].filter(Boolean).join(", "), shortNote: now.firstOnly ? `First: ${now.unit}` : now.shortNote };
  };
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : "";
  };
  return (
    <If when={shown()} else={<Nothing>{missing()}</Nothing>}>
      {(now) => (
        <View class="flex-1 justify-between" style={{ paddingTop: props.drop, maxHeight: figureHeight(props.drop) }}>
          <Text class={figureText} adjustsFontSizeToFit style={{ numberOfLines: 1 }}>
            {now().figure}
            <If when={now().unit}>
              {(unit) => <Text class="text-sm font-normal text-muted-foreground">{` ${unit()}`}</Text>}
            </If>
          </Text>
          <Words reading={now()} width={width()} form={props.widget.size === "small" ? "count" : "parts"} />
        </View>
      )}
    </If>
  );
}

/** What the figure says, its note, and who is missing from it. */
function Words(props: { reading: Reading; width: number; form: LeftOutForm }) {
  /** How many of the lines the meaning and the note take. Who is missing comes before a long name, and that before a note. */
  const lines = () => {
    const { meaning, note, responses } = props.reading;
    const free = WORD_LINES - (hasLeftOut(responses) ? 1 : 0);
    const long = safeWidth(meaning, textSize()) > props.width;
    const first = meaning === "" ? 0 : Math.min(long ? 2 : 1, free - (note === "" ? 0 : 1));
    return { meaning: first, note: note === "" ? 0 : free - first };
  };
  const note = () => {
    const { note: whole, shortNote } = props.reading;
    // Two lines break between words, so they hold less than twice as much.
    const room = lines().note > 1 ? props.width * 1.8 : props.width;
    return shortNote && figureWidth(whole, captionSize()) > room ? shortNote : whole;
  };
  /** The reasons need more room than the count, and half a reason says nothing. */
  const form = (): LeftOutForm => {
    const { responses } = props.reading;
    return hasLeftOut(responses) && leftOutWidth(responses, props.form) > props.width ? "count" : props.form;
  };
  return (
    <View class="gap-0.5" style={{ height: wordsHeight() }}>
      <If when={lines().meaning > 0}>
        <Cut class="text-sm font-medium tabular-nums text-foreground" lines={lines().meaning}>{props.reading.meaning}</Cut>
      </If>
      <If when={lines().note > 0}>
        <Cut class={`${captionText} tabular-nums text-muted-foreground`} lines={lines().note}>{note()}</Cut>
      </If>
      <LeftOutLine responses={props.reading.responses} form={form()} />
    </View>
  );
}

/** The figure at the left as in the small widget, and what it is made of at the right. */
export function SplitFace(props: FaceProps & { children: (room: FaceProps["room"]) => JSX.Element }) {
  const missing = () => isMissing(readingOf(props.widget, props.simulation, props.results));
  /** Both end at the same height. */
  const height = () => Math.min(props.room.height, figureHeight(props.drop));
  const room = () => ({ width: props.room.width - figureColumn() - COLUMN_GAP, height: height() });
  return (
    <View class="flex-1 flex-row" style={{ gap: COLUMN_GAP, maxHeight: missing() ? undefined : height() }}>
      <View style={missing() ? { flexGrow: 1, flexBasis: 0 } : { width: figureColumn() }}>
        <FigureFace {...props} width={missing() ? undefined : figureColumn()} />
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

function ShareRow(props: { item: ShareItem; form: RowForm; plan: RowPlan }) {
  const wrapped = () => props.form === "wrapped";
  return (
    <View
      class={`flex-row ${wrapped() ? "items-start" : "items-center"}`}
      style={wrapped() ? { gap: ROW_SPACE, minHeight: textLine() } : { gap: ROW_SPACE, height: textLine() }}
    >
      <View class="min-w-0 flex-1 flex-row items-center gap-2">
        <If when={props.item.mark}>{(mark) => <BandMark band={mark().position} label={mark().label} />}</If>
        <Cut class={`min-w-0 flex-1 text-sm text-foreground ${wrapped() ? "leading-4" : ""}`} lines={wrapped() ? 2 : 1}>{props.item.name}</Cut>
      </View>
      <View class="flex-row items-center" style={{ width: props.plan.barWidth, height: textLine() }}>
        <Bar share={props.item.share} />
      </View>
      <Text class={`${captionText} text-right tabular-nums text-muted-foreground`} style={{ width: props.plan.valueWidth, numberOfLines: 1 }}>
        {props.item.value}
      </Text>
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
        {(item, index) => <ShareRow item={item()} form={props.plan.forms[index()]} plan={props.plan} />}
      </Each>
      <If when={props.plan.rest > 0 && !props.restElsewhere}>
        <View style={{ paddingTop: REST_GAP - ROW_GAP }}>
          <Foot>{`and ${props.plan.rest} more`}</Foot>
        </View>
      </If>
    </View>
  );
}
