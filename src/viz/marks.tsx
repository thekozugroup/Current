import { Canvas, Text, token, View, type CanvasRenderingContext2D } from "nsh";
import type { Band } from "../api/types";
import { bandOf, type Position, positionNames, positionOf } from "./format";

export const bandColor = (band: Band): string => token(`data-${band}`);

/** Draws the mark of someone without a clear view: a question mark, unlike any of the shapes of a view. */
export function drawUnclear(cx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
  cx.fillStyle = token("muted-foreground");
  cx.font = `700 ${size}px system-ui`;
  cx.textAlign = "center";
  cx.textBaseline = "middle";
  cx.fillText("?", x, y);
}

/** Draws a view's mark for lists and legends: a triangle up, a dash, a triangle down or a question mark. */
function drawMark(cx: CanvasRenderingContext2D, band: Position, size: number): void {
  if (band === "unclear") return drawUnclear(cx, size / 2, size / 2 + 0.5, size + 3);
  cx.fillStyle = bandColor(band);
  cx.beginPath();
  if (band === "neutral") {
    cx.rect(1, size / 2 - 1.25, size - 2, 2.5);
  } else {
    const [base, tip] = band === "support" ? [size - 1.5, 1] : [1.5, size - 1];
    cx.moveTo(0.5, base);
    cx.lineTo(size - 0.5, base);
    cx.lineTo(size / 2, tip);
    cx.closePath();
  }
  cx.fill();
}

/** A view's mark. Give it `label` where no word beside it says which view it is. */
export function BandMark(props: { band: Position; label?: string; size?: number }) {
  const size = () => props.size ?? 9;
  return (
    <Canvas
      role={props.label ? "image" : undefined}
      accessibilityLabel={props.label}
      accessibilityElementsHidden={!props.label}
      class="shrink-0"
      style={{ width: size(), height: size() }}
      draw={(cx) => drawMark(cx, props.band, size())}
    />
  );
}

/** The mark of a stance, named for screen readers. */
export function StanceMark(props: { stance: number | null }) {
  return <BandMark band={positionOf(props.stance)} label={positionNames[positionOf(props.stance)]} />;
}

/** Which way a change went: a small triangle up or down, or nothing when it stayed. */
export function ChangeMark(props: { change: number }) {
  return (
    <If when={Math.round(props.change * 100) !== 0}>
      <Canvas
        accessibilityElementsHidden
        class="shrink-0"
        style={{ width: 7, height: 7 }}
        draw={(cx) => {
          const [base, tip] = props.change > 0 ? [6.5, 0.5] : [0.5, 6.5];
          cx.fillStyle = token("muted-foreground");
          cx.beginPath();
          cx.moveTo(0, base);
          cx.lineTo(7, base);
          cx.lineTo(3.5, tip);
          cx.closePath();
          cx.fill();
        }}
      />
    </If>
  );
}

/** A share as a thin bar. The number is always written beside it, so it is hidden from screen readers. */
export function Bar(props: { share: number; tone?: "ink" | "support"; class?: string }) {
  return (
    <View accessibilityElementsHidden class={`h-1.5 rounded-full bg-muted ${props.class ?? "flex-1"}`}>
      <View
        class={`h-1.5 rounded-full ${props.tone === "support" ? "bg-data-support" : "bg-subtle-foreground"}`}
        style={{ width: `${Math.max(0, Math.min(1, props.share)) * 100}%`, minWidth: props.share > 0 ? 3 : 0 }}
      />
    </View>
  );
}

const leanNames: Record<Band, string> = { support: "Leans support", neutral: "Mixed", oppose: "Leans oppose" };

/** Where the people behind a theme stand on average: a dot on a line from oppose to support. */
export function LeanTrack(props: { lean: number | null }) {
  return (
    <If when={props.lean !== null} else={<Text class="text-[12px] leading-[15px] text-muted-foreground">No views to tell where it leans</Text>}>
      <View class="flex-row items-center gap-2.5">
        <View accessibilityElementsHidden class="h-2 w-20 justify-center">
          <View class="h-px bg-track" />
          <View class="absolute left-1/2 top-0.5 h-1 w-px bg-track" />
          <View
            class="absolute top-0 size-2 rounded-full bg-foreground"
            style={{ left: `${((props.lean! + 1) / 2) * 90}%` }}
          />
        </View>
        <Text class="text-[12px] leading-[15px] text-muted-foreground">{leanNames[bandOf(props.lean!)]}</Text>
      </View>
    </If>
  );
}
