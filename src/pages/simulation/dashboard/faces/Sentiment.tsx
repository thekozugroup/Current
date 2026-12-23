import { Text, View } from "nsh";
import { captionText } from "../../../../ui";
import { shareAndCount } from "../../../../viz/format";
import { LINE_ENDS_HEIGHT, LineEnds } from "../../../../viz/LineEnds";
import { Bar } from "../../../../viz/marks";
import { ScoreLine } from "../../../../viz/ScoreLine";
import { moodsOf } from "../../words/moods";
import { feeling, sentimentSummary } from "../../words/reading";
import { CAPTION_LINE, type FaceProps, FIGURE_HEAD, FigureFace, Foot, SplitFace, TEXT_LINE } from "../parts";

/** Mean sentiment over the points of the run. */
function Line(props: { results: FaceProps["results"]; height: number }) {
  const points = () => props.results.opinion;
  return (
    <ScoreLine
      height={props.height}
      values={points().map((point) => point.meanSentiment)}
      label={sentimentSummary(points())}
    />
  );
}

const ROW_GAP = 6;
/** The three moods under a medium line, with the space over them. */
const MOODS = 3 * TEXT_LINE + 2 * ROW_GAP + 12;
/** The table under a large line: its head, and each mood under a line with a space on both sides. */
const TABLE = CAPTION_LINE + 3 * (ROW_GAP + 1 + ROW_GAP + TEXT_LINE);
/** The space around a large line and its ends. */
const AIR = 42;
const LEAST_LINE = 24;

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
            <If when={compared() ? mood().first : null}>
              {(first) => <Text class={`${captionText} w-16 text-right tabular-nums text-muted-foreground`}>{shareAndCount(first())}</Text>}
            </If>
            <Text class={`${captionText} w-16 text-right tabular-nums text-foreground`}>{shareAndCount(mood().latest)}</Text>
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
                      <Text class={`${captionText} tabular-nums text-muted-foreground`}>{shareAndCount(mood().latest)}</Text>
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
        <View style={{ height: FIGURE_HEAD }}>
          <FigureFace widget={props.widget} simulation={props.simulation} results={props.results} drop={props.drop} width={props.room.width} />
        </View>
        <If when={points().length > 1} else={<Foot>From \u22121, very negative, to +1, very positive</Foot>}>
          <View class="gap-1">
            <Line results={props.results} height={Math.max(LEAST_LINE, props.room.height - FIGURE_HEAD - TABLE - LINE_ENDS_HEIGHT - AIR)} />
            <LineEnds points={points()} text={({ meanSentiment }) => feeling(meanSentiment)} />
          </View>
        </If>
        <MoodTable results={props.results} />
      </View>
    </If>
  );
}
