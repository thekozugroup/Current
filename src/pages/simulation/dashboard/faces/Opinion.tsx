import { Canvas, Text, View } from "nsh";
import { captionText, percent } from "../../../../ui";
import { bandCenters, opinionSummary, spreadLabels } from "../../../../viz/chart-geometry";
import { Cut } from "../../../../viz/Cut";
import { bandNames, bandOrder, isEmpty, leftOutText, nobodyAnswered, shareText } from "../../../../viz/format";
import { hasLeftOut, LeftOutLine } from "../../../../viz/LeftOut";
import { BandMark } from "../../../../viz/marks";
import { BandBar, drawBands, EventNote, OpinionChart } from "../../../../viz/OpinionChart";
import { type FaceProps, Nothing } from "../parts";
import { reasonFor } from "../readings";

/** The latest shares under a chart, one column for each view. */
function BandLegend(props: { bands: FaceProps["results"]["support"]["latest"] }) {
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
/** The line that says who is missing, with the space over it. */
const LEFT_OUT = 25;

export function OpinionFace(props: FaceProps) {
  const points = () => props.results.opinion;
  const last = () => points().at(-1)!;
  const responses = () => props.results.support.responses;
  const height = () => props.room.height - (hasLeftOut(responses()) ? LEFT_OUT : 0);
  const tops = () => spreadLabels(bandCenters(last().bands).map((center) => center * height()), 17, 0, height());
  const nothing = () => (points().length < 2 ? reasonFor("opinion", props.simulation, props.results) : null);
  const hasEvents = () => points().some(({ events }) => events.length > 0);
  const answered = () => points().some(({ bands }) => !isEmpty(bands.support));
  const missingPeople = () => <LeftOutLine responses={responses()} form="parts" />;
  return (
    <If
      when={answered() || points().length === 0}
      else={<Nothing caution={responses().inDoubt ? "No result" : undefined}>{`${nobodyAnswered}${hasLeftOut(responses()) ? `: ${leftOutText(responses())}` : ""}`}</Nothing>}
    >
      <If
        when={nothing() === null}
        else={
          <View class="flex-1 justify-end gap-3">
            <Text class="text-sm text-muted-foreground">{`${nothing()}. These are the first answers.`}</Text>
            <If when={points().length === 1}>
              <BandBar bands={last().bands} class={props.widget.size === "large" ? "h-7" : "h-5"} />
              <BandLegend bands={last().bands} />
            </If>
          </View>
        }
      >
        <If
          when={props.widget.size === "large"}
          else={
            <View class="flex-1 gap-2.5">
            <View role="image" accessibilityLabel={opinionSummary(points())} class="flex-1 flex-row gap-3">
              <Canvas
                class="min-w-0 flex-1"
                draw={(cx, { width, height }) => {
                  const step = (width - EDGE * 2) / (points().length - 1);
                  drawBands(cx, points(), points().map((_, index) => EDGE + index * step), height, "card");
                }}
              />
              <View style={{ width: END_COLUMN }}>
                <Each of={[...bandOrder]} key={(band) => band}>
                  {(band, index) => (
                    <View class="absolute inset-x-0 flex-row items-center gap-1.5" style={{ top: tops()[index()] - 8 }}>
                      <BandMark band={band()} />
                      <Text class="min-w-0 flex-1 text-sm text-foreground">{bandNames[band()]}</Text>
                      <Text class="text-sm font-medium tabular-nums text-foreground">{isEmpty(last().bands.support) ? "None" : percent(last().bands[band()].share)}</Text>
                    </View>
                  )}
                </Each>
              </View>
            </View>
            {missingPeople()}
            </View>
          }
        >
          <View class="flex-1 justify-between">
            <OpinionChart embedded surface="card" points={points()} height={height() - 30 - 44 - (hasEvents() ? LEFT_OUT : 0)} />
            <EventNote points={points()} />
            <BandLegend bands={last().bands} />
            {missingPeople()}
          </View>
        </If>
      </If>
    </If>
  );
}

