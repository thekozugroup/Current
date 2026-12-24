import { Text, View } from "nsh";
import { captionText, grown, shareAndCount } from "../../../../ui";
import { lineEndsHeight, LineEnds } from "../../../../viz/LineEnds";
import { Bar } from "../../../../viz/marks";
import { ScoreLine } from "../../../../viz/ScoreLine";
import { moodsOf } from "../../words/moods";
import { feeling, sentimentSummary } from "../../words/reading";
import { captionLine, type FaceProps, figureHead, FigureFace, Foot, SplitFace, textLine } from "../parts";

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
/** The space between a medium line and the moods, and between a large line and its ends. */
const MOODS_GAP = 12;
const ENDS_GAP = 4;
/** The space over and under a large line. */
const LINE_SPACE = 19;
/** The three moods under a medium line, with the space over them. */
const moodsHeight = (): number => MOODS_GAP + 3 * textLine() + 2 * ROW_GAP;
/** The table under a large line: its head, and each mood under a line with a space on both sides. */
const tableHeight = (): number => captionLine() + 3 * (ROW_GAP + 1 + ROW_GAP + textLine());
/** What of the height a large line leaves free. */
const besidesLine = (): number => figureHead() + LINE_SPACE + ENDS_GAP + lineEndsHeight() + LINE_SPACE + tableHeight();
const LEAST_LINE = 24;

/** How people feel, in the first answers and now, each with its bar. */
function MoodTable(props: { results: FaceProps["results"] }) {
  const compared = () => props.results.opinion.length > 1 && props.results.sentiment.baseline !== null;
  return (
    <View style={{ gap: ROW_GAP }}>
      <View class="flex-row gap-2.5">
        <View class="flex-1" />
        <If when={compared()}>
          <Text class={`${captionText} text-right text-muted-foreground`} style={{ width: grown(64) }}>First</Text>
        </If>
        <Text class={`${captionText} text-right text-muted-foreground`} style={{ width: grown(64) }}>Latest</Text>
      </View>
      <Each of={moodsOf(props.results)} key={({ name }) => name}>
        {(mood) => (
          <View class="flex-row items-center gap-2.5 border-t border-border pt-1.5">
            <Text class="text-sm text-foreground" style={{ width: grown(64) }}>{mood().name}</Text>
            <Bar share={mood().latest.share} />
            <If when={compared() ? mood().first : null}>
              {(first) => <Text class={`${captionText} text-right tabular-nums text-muted-foreground`} style={{ width: grown(64) }}>{shareAndCount(first())}</Text>}
            </If>
            <Text class={`${captionText} text-right tabular-nums text-foreground`} style={{ width: grown(64) }}>{shareAndCount(mood().latest)}</Text>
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
            <View style={{ gap: MOODS_GAP }}>
              <If when={points().length > 1}>
                <Line results={props.results} height={height - moodsHeight()} />
              </If>
              <View style={{ gap: ROW_GAP }}>
                <Each of={moodsOf(props.results)} key={({ name }) => name}>
                  {(mood) => (
                    <View class="flex-row items-center justify-between gap-2" style={{ height: textLine() }}>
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
        <View style={{ height: figureHead() }}>
          <FigureFace {...props} />
        </View>
        <If when={points().length > 1} else={<Foot>From \u22121, very negative, to +1, very positive</Foot>}>
          <View style={{ gap: ENDS_GAP }}>
            <Line results={props.results} height={Math.max(LEAST_LINE, props.room.height - besidesLine())} />
            <LineEnds points={points()} text={({ meanSentiment }) => feeling(meanSentiment)} />
          </View>
        </If>
        <MoodTable results={props.results} />
      </View>
    </If>
  );
}
