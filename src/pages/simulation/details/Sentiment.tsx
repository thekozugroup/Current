import { Text, View } from "nsh";
import type { OpinionPoint, Results } from "../../../api/types";
import { Part, signed } from "../../../ui";
import { Cell, DataTable, HeadCell, TableLine } from "../../../viz/DataTable";
import { known, nobodyFelt, pointName, shareText } from "../../../viz/format";
import { LineEnds } from "../../../viz/LineEnds";
import { isMoodNoise, mayBeChance, whyChance } from "../../../viz/noise";
import { ScoreLine } from "../../../viz/ScoreLine";
import { warningsAbout } from "../words/checks";
import { moodsOf } from "../words/moods";
import { feeling, sentimentSummary } from "../words/reading";
import { Absent, Detail } from "./Detail";
import { Doubt, ResponseCounts } from "./Responses";

/** Whether there is more than one point to draw a line through, and a mood at any. */
const hasLine = (points: readonly OpinionPoint[]): boolean => points.length > 1 && points.some(({ meanSentiment }) => meanSentiment !== null);

/** Mean sentiment at every point of the run. */
export function Sentiment(props: { results: Results }) {
  const now = () => props.results.sentiment;
  const points = () => props.results.opinion;
  const lastName = () => {
    const last = points().at(-1);
    return last && points().length > 1 ? pointName(last) : "First answers";
  };
  const change = () => {
    const { mean, baselineMean } = now();
    if (mean === null || baselineMean === null || points().length < 2) return "";
    const noise = isMoodNoise(now()) ? ` The change ${mayBeChance}. ${whyChance}` : "";
    return `${signed(baselineMean)} in the first answers.${noise}`;
  };
  const compared = () => points().length > 1 && now().baseline !== null;
  return (
    <Detail>
      <View class="gap-5">
        <If when={known(now().mean)} else={<Absent>{`${nobodyFelt}.`}</Absent>}>
          {(mean) => (
            <Text class="text-2xl font-semibold tabular-nums text-foreground">
              {signed(mean().value)}
              <Text class="text-sm font-normal text-muted-foreground">{` ${(now().label ?? "").toLowerCase()}`}</Text>
            </Text>
          )}
        </If>
        <If when={change()}>{(text) => <Text class="text-sm text-foreground">{text()}</Text>}</If>
        <Doubt warning={warningsAbout(props.results, "missingMood")} />
        <If when={moodsOf(props.results).length > 0}>
          <DataTable label="How people feel">
            <TableLine head>
              <HeadCell class="flex-1">People who feel</HeadCell>
              <If when={compared()}>
                <HeadCell width={132} align="right">First answers</HeadCell>
              </If>
              <HeadCell width={132} align="right">{lastName()}</HeadCell>
            </TableLine>
            <Each of={moodsOf(props.results)} key={({ name }) => name}>
              {(mood) => (
                <TableLine>
                  <Cell class="flex-1">{mood().name}</Cell>
                  <If when={compared() ? mood().first : null}>
                    {(first) => <Cell width={132} align="right">{shareText(first())}</Cell>}
                  </If>
                  <Cell width={132} align="right">{shareText(mood().latest)}</Cell>
                </TableLine>
              )}
            </Each>
          </DataTable>
        </If>
        <If when={hasLine(points())}>
          <Part title="Over the run">
            <ScoreLine
              height={96}
              values={points().map((point) => point.meanSentiment)}
              label={sentimentSummary(points())}
            />
            <LineEnds points={points()} text={({ meanSentiment }) => feeling(meanSentiment)} />
          </Part>
        </If>
        <ResponseCounts last={now().responses} first={now().baselineResponses} source={props.results.finalSource} as="a mood" doubted={warningsAbout(props.results, "missingMood") !== undefined} />
      </View>
    </Detail>
  );
}

/** The values of the line over the run. */
export function SentimentPoints(props: { results: Results }) {
  return (
    <If when={hasLine(props.results.opinion)}>
      <DataTable label="Sentiment at each point">
        <TableLine head>
          <HeadCell class="flex-1">Point</HeadCell>
          <HeadCell width={120} align="right">Mean sentiment</HeadCell>
        </TableLine>
        <Each of={props.results.opinion} key={(point) => `${point.stage}-${point.round}`}>
          {(point) => (
            <TableLine>
              <Cell class="flex-1">{pointName(point())}</Cell>
              <Cell width={120} align="right">{feeling(point().meanSentiment)}</Cell>
            </TableLine>
          )}
        </Each>
      </DataTable>
    </If>
  );
}
