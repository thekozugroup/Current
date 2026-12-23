import { Canvas, Text, View } from "nsh";
import type { Bands, OpinionPoint } from "../../../../api/types";
import { captionText, percent } from "../../../../ui";
import { bandCenters, opinionSummary, spreadLabels } from "../../../../viz/chart-geometry";
import { Cut } from "../../../../viz/Cut";
import { bandNames, bandOrder, isEmpty, leftOutText, nobodyAnswered, shareText } from "../../../../viz/format";
import { hasLeftOut, LeftOutLine } from "../../../../viz/LeftOut";
import { BandMark } from "../../../../viz/marks";
import { AXIS_HEIGHT, BandBar, drawBands, EventNote, OpinionChart } from "../../../../viz/OpinionChart";
import { reasonFor } from "../../words/run";
import { CAPTION_LINE, type FaceProps, Nothing, TEXT_LINE } from "../parts";

/** The latest shares under a chart, one column for each view. */
function BandLegend(props: { bands: Bands }) {
  return (
    <View class="flex-row gap-2">
      <Each of={[...bandOrder]} key={(band) => band}>
        {(band) => (
          <View class="min-w-0 flex-1 gap-0.5">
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

const END_COLUMN = 104;
const EDGE = 1;
/** A name with its share, about as high as the space that two of them need. */
const LABEL = TEXT_LINE + 1;
/** A line under the chart with the space over it: who is missing, or when there was news. */
const NOTE_LINE = CAPTION_LINE + 10;
/** The legend of the large widget, with the space over it. */
const LEGEND = TEXT_LINE + 2 + CAPTION_LINE + 11;

/** The shares over the rounds, with the latest ones at the end of the bands. */
function MediumChart(props: { points: OpinionPoint[]; bands: Bands; height: number }) {
  const tops = () => spreadLabels(bandCenters(props.bands).map((center) => center * props.height), LABEL, 0, props.height);
  return (
    <View role="image" accessibilityLabel={opinionSummary(props.points)} class="flex-1 flex-row gap-3">
      <Canvas
        class="min-w-0 flex-1"
        draw={(cx, { width, height }) => {
          const step = (width - EDGE * 2) / (props.points.length - 1);
          drawBands(cx, props.points, props.points.map((_, index) => EDGE + index * step), height, "card");
        }}
      />
      <View style={{ width: END_COLUMN }}>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band, index) => (
            <View class="absolute inset-x-0 flex-row items-center gap-1.5" style={{ top: tops()[index()] - TEXT_LINE / 2 }}>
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
  const height = () => props.room.height - (hasLeftOut(responses()) ? NOTE_LINE : 0);
  const chartHeight = () => height() - AXIS_HEIGHT - LEGEND - (points().some(({ events }) => events.length > 0) ? NOTE_LINE : 0);
  const answered = () => points().some(({ bands }) => !isEmpty(bands.support));
  const only = () => (points().length === 1 ? points()[0] : null);
  const latest = () => (points().length > 1 ? points().at(-1) : undefined);
  return (
    <If
      when={answered() || points().length === 0}
      else={<Nothing caution={responses().inDoubt ? "No result" : undefined}>{`${nobodyAnswered}${hasLeftOut(responses()) ? `: ${leftOutText(responses())}` : ""}`}</Nothing>}
    >
      <If
        when={latest()}
        else={
          <View class="flex-1 justify-end gap-3">
            <Text class="text-sm text-muted-foreground">{`${reasonFor("opinion", props.simulation, props.results)}. These are the first answers.`}</Text>
            <If when={only()}>
              {(point) => (
                <>
                  <BandBar bands={point().bands} class={large() ? "h-7" : "h-5"} />
                  <BandLegend bands={point().bands} />
                </>
              )}
            </If>
          </View>
        }
      >
        {(point) => (
          <View class={large() ? "flex-1 justify-between" : "flex-1 gap-2.5"}>
            <If when={large()} else={<MediumChart points={points()} bands={point().bands} height={height()} />}>
              <OpinionChart embedded surface="card" points={points()} height={chartHeight()} />
              <EventNote points={points()} />
              <BandLegend bands={point().bands} />
            </If>
            <LeftOutLine responses={responses()} form="parts" />
          </View>
        )}
      </If>
    </If>
  );
}
