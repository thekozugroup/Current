import { Canvas, Text, token, View, type CanvasRenderingContext2D } from "nsh";
import { captionText, inPoints, markSize } from "../ui";
import type { Band } from "../api/types";
import { bandOf, known, type Position, positionNames, positionOf } from "./format";
import { MARK_REACH } from "./graph-geometry";

export const bandColor = (band: Band): string => token(`data-${band}`);

/** Type on a canvas, which takes no class. `size` is one of the theme's steps in points, 11 for `text-xs`. */
export const canvasFont = (size: number, weight = 400): string => `${weight} ${size}px system-ui`;

/** Draws the mark of someone without a clear view: a question mark, unlike any of the shapes of a view. */
export function drawUnclear(cx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
  cx.fillStyle = token("muted-foreground");
  cx.font = canvasFont(size, 700);
  cx.textAlign = "center";
  cx.textBaseline = "middle";
  cx.fillText("?", x, y);
}

/**
 * Draws a view's shape around a point, the same wherever a view is shown: a filled circle for support, a ring for
 * neutral, a filled diamond for oppose and a question mark without a clear view. `surface` is the colour behind it,
 * which keeps it apart from lines and neighbours in the graph.
 */
export function drawView(
  cx: CanvasRenderingContext2D,
  view: Position,
  { x, y }: { x: number; y: number },
  radius: number,
  surface?: string,
): void {
  if (view === "unclear") {
    if (surface) {
      cx.fillStyle = surface;
      cx.beginPath();
      cx.arc(x, y, radius + 1.5, 0, Math.PI * 2);
      cx.fill();
    }
    return drawUnclear(cx, x, y + 0.5, Math.max(12, radius * 2.2));
  }
  const line = Math.max(1.75, radius * 0.3);
  cx.beginPath();
  if (view === "oppose") {
    const reach = radius * MARK_REACH;
    cx.moveTo(x, y - reach);
    cx.lineTo(x + reach, y);
    cx.lineTo(x, y + reach);
    cx.lineTo(x - reach, y);
    cx.closePath();
  } else {
    cx.arc(x, y, radius, 0, Math.PI * 2);
  }
  if (surface) {
    cx.strokeStyle = surface;
    cx.lineWidth = 3;
    cx.stroke();
  }
  if (view !== "neutral") {
    cx.fillStyle = bandColor(view);
    cx.fill();
    return;
  }
  if (surface) {
    cx.fillStyle = surface;
    cx.fill();
  }
  cx.strokeStyle = bandColor("neutral");
  cx.lineWidth = line;
  cx.beginPath();
  cx.arc(x, y, radius - line / 2, 0, Math.PI * 2);
  cx.stroke();
}

/** How large the mark of a view is beside a line of text. */
const VIEW_MARK = 9;

/** A view's mark in lists, tables and legends. Give it `label` where no word beside it says which view it is. */
export function BandMark(props: { band: Position; label?: string; size?: number }) {
  const size = () => props.size ?? VIEW_MARK;
  return (
    <Canvas
      role={props.label ? "image" : undefined}
      accessibilityLabel={props.label}
      accessibilityElementsHidden={!props.label}
      class="shrink-0"
      style={{ width: size(), height: size() }}
      // A diamond reaches further than a circle of the same area.
      draw={(cx) => drawView(cx, props.band, { x: size() / 2, y: size() / 2 }, props.band === "oppose" ? size() / 2.4 : size() / 2 - 0.5)}
    />
  );
}

/** The mark of a stance, named for screen readers. */
export function StanceMark(props: { stance: number | null }) {
  return <BandMark band={positionOf(props.stance)} label={positionNames[positionOf(props.stance)]} />;
}

const CHANGE_MARK = 7;

/** Which way a change went: a small triangle up or down, or nothing when it stayed. */
export function ChangeMark(props: { change: number }) {
  return (
    <If when={inPoints(props.change) !== 0}>
      <Canvas
        accessibilityElementsHidden
        class="shrink-0"
        style={{ width: CHANGE_MARK, height: CHANGE_MARK }}
        draw={(cx) => {
          const [base, tip] = props.change > 0 ? [CHANGE_MARK - 0.5, 0.5] : [0.5, CHANGE_MARK - 0.5];
          cx.fillStyle = token("muted-foreground");
          cx.beginPath();
          cx.moveTo(0, base);
          cx.lineTo(CHANGE_MARK, base);
          cx.lineTo(CHANGE_MARK / 2, tip);
          cx.closePath();
          cx.fill();
        }}
      />
    </If>
  );
}

/** A share as a thin bar. The number is always written beside it, so it is hidden from screen readers. */
export function Bar(props: { share: number; class?: string }) {
  return (
    <View accessibilityElementsHidden class={`h-1.5 rounded-full bg-muted ${props.class ?? "flex-1"}`}>
      <View
        class="h-1.5 rounded-full bg-mark"
        style={{ width: `${Math.max(0, Math.min(1, props.share)) * 100}%`, minWidth: props.share > 0 ? 3 : 0 }}
      />
    </View>
  );
}

/** Which way the people behind a theme lean. */
export const leanNames: Record<Band, string> = { support: "Leans support", neutral: "Mixed", oppose: "Leans oppose" };

/** Said of a lean that too many views are missing from. */
export const unsureLean = "but many views are missing";

const DOT = 8;
/** A dot at a place from 0 to 1 on a line of a width, for a value that is written beside it. The line can have a tick in its middle. */
export function DotOnLine(props: { at: number; width: number; middle?: boolean }) {
  return (
    <View accessibilityElementsHidden class="justify-center" style={{ width: props.width, height: DOT }}>
      <View class="h-px bg-track" />
      <If when={props.middle}>
        <View class="absolute left-1/2 top-0.5 h-1 w-px bg-track" />
      </If>
      <View class="absolute top-0 rounded-full bg-foreground" style={{ width: DOT, height: DOT, left: props.at * (props.width - DOT) }} />
    </View>
  );
}

const LEAN_TRACK = 80;
/** Where the people behind a theme stand on average: a dot on a line from oppose to support. */
export function LeanTrack(props: { lean: number | null; /** Set when so many views are missing that they could lean another way. */ inDoubt: boolean }) {
  return (
    <If when={known(props.lean)} else={<Text class={`${captionText} text-muted-foreground`}>No views to tell where it leans</Text>}>
      {(lean) => (
        <View class="flex-row items-center gap-2.5">
          <DotOnLine at={(lean().value + 1) / 2} width={LEAN_TRACK} middle />
          <Text class={`${captionText} text-muted-foreground`}>{`${leanNames[bandOf(lean().value)]}${props.inDoubt ? `, ${unsureLean}` : ""}`}</Text>
        </View>
      )}
    </If>
  );
}

/** The mark of news that reached people in a round. */
export function NewsDot(props: { class?: string }) {
  return <View class={`${markSize} shrink-0 rounded-full bg-foreground ${props.class ?? ""}`} />;
}
