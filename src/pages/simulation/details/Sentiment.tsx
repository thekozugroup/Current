import { Text, View } from "nsh";
import type { OpinionPoint, Results } from "../../../api/types";
import { signed } from "../../../ui";
import { Cell, DataTable, HeadCell, TableLine } from "../../../viz/DataTable";
import { known, nobodyFelt, pointName, shareText } from "../../../viz/format";
import { LineEnds } from "../../../viz/LineEnds";
import { ScoreLine } from "../../../viz/ScoreLine";
import { moodsOf } from "../words/moods";
import { feeling, sentimentSummary } from "../words/reading";
import { Absent, Detail } from "./Detail";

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
        <If when={moodsOf(props.results).length > 0}>
          <DataTable label="How people feel">
            <TableLine head>
              <HeadCell class="flex-1">People who feel</HeadCell>
              <If when={compared()}>
                <HeadCell class="w-[132px]" align="right">First answers</HeadCell>
              </If>
              <HeadCell class="w-[132px]" align="right">{lastName()}</HeadCell>
            </TableLine>
            <Each of={moodsOf(props.results)} key={({ name }) => name}>
              {(mood) => (
                <TableLine>
                  <Cell class="flex-1">{mood().name}</Cell>
                  <If when={compared() ? mood().first : null}>
                    {(first) => <Cell class="w-[132px]" align="right">{shareText(first())}</Cell>}
                  </If>
                  <Cell class="w-[132px]" align="right">{shareText(mood().latest)}</Cell>
                </TableLine>
              )}
            </Each>
          </DataTable>
        </If>
        <If when={hasLine(points())}>
          <ScoreLine
            height={120}
            values={points().map((point) => point.meanSentiment)}
            label={sentimentSummary(points())}
          />
          <LineEnds points={points()} text={({ meanSentiment }) => feeling(meanSentiment)} />
        </If>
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
          <HeadCell class="w-[120px]" align="right">Mean sentiment</HeadCell>
        </TableLine>
        <Each of={props.results.opinion} key={(point) => `${point.stage}-${point.round}`}>
          {(point) => (
            <TableLine>
              <Cell class="flex-1">{pointName(point())}</Cell>
              <Cell class="w-[120px]" align="right">{feeling(point().meanSentiment)}</Cell>
            </TableLine>
          )}
        </Each>
      </DataTable>
    </If>
  );
}
