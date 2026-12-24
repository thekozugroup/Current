import { Canvas, Text, View } from "nsh";
import type { Bands, OpinionPoint } from "../../../../api/types";
import { captionText, Cut, grown, percent } from "../../../../ui";
import { bandCenters, opinionSummary, spreadLabels } from "../../../../viz/chart-geometry";
import { bandNames, bandOrder, isEmpty, leftOutText, nobodyAnswered, shareText } from "../../../../viz/format";
import { hasLeftOut, LeftOutLine } from "../../../../viz/LeftOut";
import { BandMark } from "../../../../viz/marks";
import { axisHeight, BandBar, drawBands, EventNote, OpinionChart } from "../../../../viz/OpinionChart";
import { reasonFor } from "../../words/run";
import { captionLine, type FaceProps, Foot, Nothing, textLine } from "../parts";

/** The latest shares under a chart, one column for each view. */
function BandLegend(props: { bands: Bands }) {
  return (
    <View class="flex-row gap-2">
      <Each of={[...bandOrder]} key={(band) => band}>
        {(band) => (
          <View class="min-w-0 flex-1" style={{ gap: SHARE_GAP }}>
            <View class="flex-row items-center gap-1.5">
              <BandMark band={band()} />
              <Text class="text-sm font-medium text-foreground">{bandNames[band()]}</Text>
            </View>
            <Cut class={`${captionText} tabular-nums text-muted-foreground`}>{shareText(props.bands[band()])}</Cut>
          </View>
        )}
      </Each>
    </View>
  );
}

const endColumn = (): number => grown(104);
const EDGE = 1;
/** The least space between two names at the end of the bands, over the line under the chart, and over the legend. */
const LABEL_GAP = 1;
const NOTE_GAP = 10;
const LEGEND_GAP = 11;
/** Between a view in the legend and its share. */
const SHARE_GAP = 2;
const labelHeight = (): number => textLine() + LABEL_GAP;
/** A line under the chart with the space over it: who is missing, or when there was news. */
const noteLine = (): number => NOTE_GAP + captionLine();
/** The legend of the large widget, with the space over it. */
const legendHeight = (): number => LEGEND_GAP + textLine() + SHARE_GAP + captionLine();

/** The shares over the rounds, with the latest ones at the end of the bands. */
function MediumChart(props: { points: OpinionPoint[]; bands: Bands; height: number }) {
  const tops = () => spreadLabels(bandCenters(props.bands).map((center) => center * props.height), labelHeight(), 0, props.height);
  return (
    <View role="image" accessibilityLabel={opinionSummary(props.points)} class="flex-1 flex-row gap-3">
      <Canvas
        class="min-w-0 flex-1"
        draw={(cx, { width, height }) => {
          const step = (width - EDGE * 2) / (props.points.length - 1);
          drawBands(cx, props.points, props.points.map((_, index) => EDGE + index * step), height, "card");
        }}
      />
      <View style={{ width: endColumn() }}>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band, index) => (
            <View class="absolute inset-x-0 flex-row items-center gap-1.5" style={{ top: tops()[index()] - textLine() / 2 }}>
              <BandMark band={band()} />
              <Text class="min-w-0 flex-1 text-sm text-foreground">{bandNames[band()]}</Text>
              <Text class="text-sm font-medium tabular-nums text-foreground">
                {isEmpty(props.bands.support) ? "None" : percent(props.bands[band()].share)}
              </Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

export function OpinionFace(props: FaceProps) {
  const points = () => props.results.opinion;
  const responses = () => props.results.support.responses;
  const large = () => props.widget.size === "large";
  const height = () => props.room.height - (hasLeftOut(responses()) ? noteLine() : 0);
  const chartHeight = () => height() - axisHeight() - legendHeight() - (points().some(({ events }) => events.length > 0) ? noteLine() : 0);
  const answered = () => points().some(({ bands }) => !isEmpty(bands.support));
  const latest = () => (points().length > 1 ? points().at(-1) : undefined);
  return (
    <If
      when={answered() || points().length === 0}
      else={<Nothing>{`${nobodyAnswered}${hasLeftOut(responses()) ? `: ${leftOutText(responses())}` : ""}`}</Nothing>}
    >
      <If
        when={latest()}
        else={
          <If when={points()[0]}>
            {(point) => (
              <View class="flex-1 justify-between">
                <Foot>{props.simulation.status === "running" ? "First answers" : `First answers. ${reasonFor("opinion", props.simulation, props.results)}`}</Foot>
                <BandBar bands={point().bands} class="h-5" />
                <BandLegend bands={point().bands} />
              </View>
            )}
          </If>
        }
      >
        {(point) => (
          <View class={`flex-1 ${large() ? "justify-between" : ""}`} style={{ gap: large() ? 0 : NOTE_GAP }}>
            <If when={large()} else={<MediumChart points={points()} bands={point().bands} height={height()} />}>
              <OpinionChart embedded surface="card" points={points()} height={chartHeight()} />
              <EventNote points={points()} />
              <BandLegend bands={point().bands} />
            </If>
            <LeftOutLine responses={responses()} form="parts" legend />
          </View>
        )}
      </If>
    </If>
  );
}
