import { Canvas, signal, Text, token, View, type CanvasRenderingContext2D } from "nsh";
import type { Band, Bands, OpinionPoint } from "../api/types";
import { captionText, Cut, focusRing, grown, Spoken } from "../ui";
import { axisLabels, bandCenters, nearest, opinionSummary, pointSummary, spreadLabels, stretches } from "./chart-geometry";
import { bandNames, bandOrder, inList, isEmpty, nobodyAnswered, pointName, shareText } from "./format";
import { BandMark, bandColor, canvasFont, NewsDot } from "./marks";
import { figureWidth } from "./share-rows";

const PLOT_HEIGHT = 200;
/** What the axis takes under the plot. */
export const axisHeight = (): number => grown(30);
const left = (): number => grown(38);
/** Room for half of a round tick at the last point. */
const RIGHT = 6;
const labelGap = (): number => grown(34);

const xOf = (index: number, count: number, width: number): number =>
  left() + (index / Math.max(1, count - 1)) * (width - left() - RIGHT);

/** How far to each side a point stands out that has no answers next to it. */
const ALONE = 4;

/**
 * Draws the shares as a stack that fills `height`. A line in the surface's colour keeps neighbours apart, and a
 * point nobody answered at leaves a gap.
 */
export function drawBands(
  cx: CanvasRenderingContext2D,
  points: readonly OpinionPoint[],
  x: readonly number[],
  height: number,
  surface: "background" | "card",
): void {
  for (const stretch of stretches(points.map((point) => !isEmpty(point.bands.support)))) {
    const alone = stretch.length === 1;
    const at = alone ? [stretch[0], stretch[0]] : stretch;
    const left = x[0];
    const right = x[x.length - 1];
    const xs = alone
      ? [Math.max(left, x[at[0]] - ALONE), Math.min(right, x[at[0]] + ALONE)]
      : stretch.map((index) => x[index]);
    drawStretch(cx, at.map((index) => points[index]), xs, height, surface);
  }
}

function drawStretch(
  cx: CanvasRenderingContext2D,
  points: readonly OpinionPoint[],
  x: readonly number[],
  height: number,
  surface: "background" | "card",
): void {
  const trace = (shares: number[]) =>
    shares.forEach((share, index) => (index === 0 ? cx.moveTo(x[0], share * height) : cx.lineTo(x[index], share * height)));
  let above = points.map(() => 0);
  for (const band of bandOrder) {
    const below = points.map((point, index) => above[index] + point.bands[band].share);
    cx.fillStyle = bandColor(band);
    cx.beginPath();
    trace(above);
    for (let index = below.length - 1; index >= 0; index--) cx.lineTo(x[index], below[index] * height);
    cx.closePath();
    cx.fill();
    if (band !== "support") {
      cx.strokeStyle = token(surface);
      cx.lineWidth = 1.5;
      cx.beginPath();
      trace(above);
      cx.stroke();
    }
    above = below;
  }
}

/** The final share of each band, level with its part of the chart. */
function EndLabels(props: { bands: Bands }) {
  const tops = () =>
    spreadLabels(
      bandCenters(props.bands).map((center) => center * PLOT_HEIGHT),
      labelGap(),
      0,
      PLOT_HEIGHT,
    );
  return (
    <If
      when={!isEmpty(props.bands.support)}
      else={<Text class="shrink-0 self-start pl-3 text-xs text-muted-foreground" style={{ width: grown(128) }}>{nobodyAnswered}</Text>}
    >
      <View class="shrink-0" style={{ width: grown(128), height: PLOT_HEIGHT }}>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band, index) => (
            <View class="absolute left-3 right-0" style={{ top: tops()[index()] - grown(15) }}>
              <View class="flex-row items-center gap-1.5">
                <BandMark band={band()} />
                <Text class="text-sm font-medium text-foreground">{bandNames[band()]}</Text>
              </View>
              <View style={{ paddingLeft: MARK_SPACE }}>
                <Cut class="text-xs tabular-nums text-muted-foreground">{shareText(props.bands[band()])}</Cut>
              </View>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}

/** The space inside the card of a point at each side, with its border. */
const CARD_EDGE = 11;
/** A mark with the space after it, which the shares under a name begin behind too. */
const MARK_SPACE = 15;
/** Room for the longest name of a view, and the least between it and its share. */
const NAME_ROOM = 52;
const SHARE_SPACE = 12;
/** What stands beside the shares of a point. */
const cardRest = (): number => 2 * CARD_EDGE + MARK_SPACE + grown(NAME_ROOM) + SHARE_SPACE;
/** How wide the card of a point is, so that each share stays on one line. */
export const cardWidth = (bands: Bands): number =>
  cardRest() + Math.ceil(Math.max(...bandOrder.map((band) => figureWidth(shareText(bands[band]), grown(11)))));

/** The three shares at the point under the pointer. */
function PointCard(props: { point: OpinionPoint; x: number; width: number }) {
  const onLeft = () => props.x > props.width / 2;
  const width = () => cardWidth(props.point.bands);
  return (
    <View
      class="absolute top-2 gap-1 rounded-(--radius-control) border border-border bg-popover px-2.5 py-2"
      style={{ width: width(), left: Math.max(0, onLeft() ? props.x - width() - 10 : Math.min(props.x + 10, props.width - width())), pointerEvents: "none" }}
    >
      <Text class="text-xs font-semibold text-popover-foreground">{pointName(props.point)}</Text>
      <Each of={[...bandOrder]} key={(band) => band}>
        {(band) => (
          <View class="flex-row items-center gap-1.5">
            <BandMark band={band()} />
            <Text class="shrink-0 text-xs text-muted-foreground">{bandNames[band()]}</Text>
            <Text class="flex-1 text-right text-xs tabular-nums text-popover-foreground">
              {shareText(props.point.bands[band()])}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/**
 * Support, neutral and oppose shares from the first answers to the final poll, as a stack. The pointer or
 * the arrow keys read off a point.
 */
export function OpinionChart(props: {
  points: OpinionPoint[];
  /** How high the plot is, without its axis. */
  height?: number;
  surface?: "background" | "card";
  /** Inside something that is pressed as a whole: it has no labels at its end and takes no keyboard focus. */
  embedded?: boolean;
}) {
  const plot = () => props.height ?? PLOT_HEIGHT;
  const width = signal(0);
  const picked = signal<number | null>(null);
  /** The point the arrow keys chose, to be said. What the pointer passes is not. */
  const chosen = signal("");
  const last = () => props.points.length - 1;
  const at = () => Math.min(picked() ?? 0, last());
  const xs = () => props.points.map((_, index) => xOf(index, props.points.length, width()));
  return (
    <View class="flex-row">
      <Spoken text={chosen()} />
      <View
        role="image"
        accessibilityLabel={opinionSummary(props.points)}
        accessibilityValue={{ text: picked() === null ? undefined : pointSummary(props.points[at()]) }}
        testID="opinion-chart"
        focusable={!props.embedded}
        captureKeys={["left", "right"]}
        class={`flex-1 rounded-(--radius-tick) ${focusRing}`}
        style={{ height: plot() + axisHeight() }}
        onLayout={({ bounds }) => width.set(bounds.size.width)}
        onMouseMove={(e) => picked.set(nearest(xs(), e.position.x))}
        onMouseLeave={() => picked.set(null)}
        onBlur={() => {
          picked.set(null);
          chosen.set("");
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight") picked.set(picked() === null ? 0 : Math.min(last(), at() + 1));
          else if (e.key === "ArrowLeft") picked.set(picked() === null ? last() : Math.max(0, at() - 1));
          else return;
          chosen.set(pointSummary(props.points[at()]));
        }}
      >
        <Canvas
          class="absolute inset-0"
          draw={(cx, size) => {
            const points = props.points;
            const x = points.map((_, index) => xOf(index, points.length, size.width));
            const y = (share: number) => share * plot();
            cx.font = canvasFont(grown(11));
            cx.textBaseline = "middle";

            drawBands(cx, points, x, plot(), props.surface ?? "background");

            cx.textAlign = "right";
            for (const [share, label] of [
              [0, "100%"],
              [0.5, "50%"],
              [1, "0%"],
            ] as const) {
              cx.fillStyle = token("subtle-foreground");
              cx.fillText(label, left() - 8, Math.min(plot() - 5, Math.max(6, y(share))));
            }
            cx.fillStyle = token(props.surface ?? "background");
            cx.globalAlpha = 0.45;
            cx.fillRect(left(), plot() / 2 - 0.5, size.width - left() - RIGHT, 1);
            cx.globalAlpha = 1;

            points.forEach((point, index) => {
              if (point.events.length > 0) {
                cx.fillStyle = token("foreground");
                cx.beginPath();
                cx.arc(x[index], plot() + 8, 3.5, 0, Math.PI * 2);
              } else {
                cx.fillStyle = token("tick");
                cx.beginPath();
                cx.roundRect(x[index] - 1, plot() + 4, 2, 8, 1);
              }
              cx.fill();
            });

            cx.textAlign = "center";
            cx.fillStyle = token("subtle-foreground");
            for (const { text, center } of axisLabels(points, x, [left() - 1, size.width], (text) => cx.measureText(text).width)) {
              cx.fillText(text, center, plot() + 12 + grown(10));
            }
          }}
        />
        <Canvas
          class="absolute inset-0"
          style={{ pointerEvents: "none" }}
          draw={(cx, size) => {
            if (picked() === null) return;
            cx.strokeStyle = token("foreground");
            cx.lineWidth = 1;
            const x = xOf(at(), props.points.length, size.width);
            cx.beginPath();
            cx.moveTo(x, 0);
            cx.lineTo(x, plot());
            cx.stroke();
          }}
        />
        <If when={picked() !== null}>
          <PointCard point={props.points[at()]} x={xs()[at()]} width={width()} />
        </If>
      </View>
      <If when={!props.embedded}>
        <EndLabels bands={props.points[last()].bands} />
      </If>
    </View>
  );
}

/** What the dots on the axis stand for: "News in rounds 3 and 5". Draws nothing for a run without news. */
export function EventNote(props: { points: OpinionPoint[] }) {
  const rounds = () => props.points.filter(({ events }) => events.length > 0).map(({ round }) => String(round));
  return (
    <If when={rounds().length > 0}>
      <View class="flex-row items-center gap-1.5">
        <NewsDot />
        <Cut class={`${captionText} min-w-0 flex-1 text-muted-foreground`}>
          {`News in ${rounds().length === 1 ? "round" : "rounds"} ${inList(rounds())}`}
        </Cut>
      </View>
    </If>
  );
}

const bandFills: Record<Band, string> = {
  support: "bg-data-support",
  neutral: "bg-data-neutral",
  oppose: "bg-data-oppose",
};

/** One point's three shares as one bar. What it says is written beside it. */
export function BandBar(props: { bands: Bands; class?: string }) {
  const shown = () => bandOrder.filter((band) => props.bands[band].count > 0);
  return (
    <View accessibilityElementsHidden class={`flex-row gap-0.5 ${props.class ?? "h-7"}`}>
      <Each of={shown()} key={(band) => band}>
        {(band) => (
          <View class={`rounded-(--radius-tick) ${bandFills[band()]}`} style={{ flexGrow: props.bands[band()].count, flexBasis: 0 }} />
        )}
      </Each>
    </View>
  );
}

/** One point's three shares side by side, with their names. */
export function StackedBar(props: { bands: Bands; label: string }) {
  return (
    <View role="image" accessibilityLabel={props.label} class="gap-2">
      <BandBar bands={props.bands} />
      <View class="flex-row flex-wrap gap-x-6 gap-y-1">
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band) => (
            <View class="flex-row items-center gap-1.5">
              <BandMark band={band()} />
              <Text class="text-sm font-medium text-foreground">{bandNames[band()]}</Text>
              <Text class="text-sm tabular-nums text-muted-foreground">
                {shareText(props.bands[band()])}
              </Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}
