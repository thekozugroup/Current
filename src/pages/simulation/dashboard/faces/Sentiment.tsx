import { Text, View } from "nsh";
import type { Share } from "../../../../api/types";
import { captionText, percent } from "../../../../ui";
import { pointName } from "../../../../viz/format";
import { Bar } from "../../../../viz/marks";
import { ScoreLine } from "../../../../viz/ScoreLine";
import { type FaceProps, FigureFace, Foot, LineEnds, SplitFace } from "../parts";
import { feeling, moodsOf } from "../readings";

const countText = (share: Share): string => `${percent(share.share)} \u00b7 ${share.count}`;

/** Mean sentiment over the points of the run. */
function Line(props: { results: FaceProps["results"]; height: number }) {
  const points = () => props.results.opinion;
  return (
    <ScoreLine
      height={props.height}
      values={points().map((point) => point.meanSentiment)}
      label={`Sentiment. ${points().map((point) => `${pointName(point)}: ${feeling(point.meanSentiment)}`).join(", ")}`}
    />
  );
}

/** Three rows of 16 points with 6 between them, and the space over them. */
const MOODS = 72;
/** The figure with its words, and the table under a large line with the values at its ends. */
const HEAD = 100;
const TABLE = 118;
const ENDS = 32;

/** How people feel, in the first answers and now, each with its bar. */
function MoodTable(props: { results: FaceProps["results"] }) {
  const compared = () => props.results.opinion.length > 1 && props.results.sentiment.baseline !== null;
  return (
    <View class="gap-1.5">
      <View class="flex-row gap-2.5">
        <View class="flex-1" />
        <If when={compared()}>
          <Text class={`${captionText} w-16 text-right text-muted-foreground`}>First</Text>
        </If>
        <Text class={`${captionText} w-16 text-right text-muted-foreground`}>Latest</Text>
      </View>
      <Each of={moodsOf(props.results)} key={({ name }) => name}>
        {(mood) => (
          <View class="flex-row items-center gap-2.5 border-t border-border pt-1.5">
            <Text class="w-16 text-sm text-foreground">{mood().name}</Text>
            <Bar share={mood().latest.share} />
            <If when={compared()}>
              <Text class={`${captionText} w-16 text-right tabular-nums text-muted-foreground`}>{countText(mood().first!)}</Text>
            </If>
            <Text class={`${captionText} w-16 text-right tabular-nums text-foreground`}>{countText(mood().latest)}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

export function SentimentFace(props: FaceProps) {
  const points = () => props.results.opinion;
  const felt = () => props.results.sentiment.mean !== null;
  return (
    <If
      when={props.widget.size === "large" && felt()}
      else={
        <SplitFace {...props}>
          {({ height }) => (
            <View class="gap-3">
              <If when={points().length > 1}>
                <Line results={props.results} height={height - MOODS} />
              </If>
              <View class="gap-1.5">
                <Each of={moodsOf(props.results)} key={({ name }) => name}>
                  {(mood) => (
                    <View class="h-4 flex-row items-center justify-between gap-2">
                      <Text class="text-sm text-foreground">{mood().name}</Text>
                      <Text class={`${captionText} tabular-nums text-muted-foreground`}>{countText(mood().latest)}</Text>
                    </View>
                  )}
                </Each>
              </View>
            </View>
          )}
        </SplitFace>
      }
    >
      <View class="flex-1 justify-between">
        <View style={{ height: HEAD }}>
          <FigureFace {...props} width={props.room.width} />
        </View>
        <If when={points().length > 1} else={<Foot>From \u22121, very negative, to +1, very positive</Foot>}>
          <View class="gap-1">
            <Line results={props.results} height={Math.max(24, props.room.height - HEAD - TABLE - ENDS - 24)} />
            <LineEnds points={points()} text={({ meanSentiment }) => feeling(meanSentiment)} />
          </View>
        </If>
        <MoodTable results={props.results} />
      </View>
    </If>
  );
}
