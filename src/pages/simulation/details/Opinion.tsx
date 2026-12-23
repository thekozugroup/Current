import { signal, Text, View } from "nsh";
import type { OpinionPoint, Results } from "../../../api/types";
import { Button, grown, whole } from "../../../ui";
import { opinionSummary } from "../../../viz/chart-geometry";
import { bandNames, bandOrder, leftOut, pointName, shareText } from "../../../viz/format";
import { BandMark, NewsDot } from "../../../viz/marks";
import { OpinionChart, StackedBar } from "../../../viz/OpinionChart";
import { hasLeftOut, LeftOutLine } from "../../../viz/LeftOut";
import { Cell, DataTable, HeadCell, TableLine } from "../../../viz/DataTable";
import { ifInDoubt } from "../words/reading";
import { Detail } from "./Detail";

/** The news of a run, each under the round it reached people in. */
export function EventList(props: { points: OpinionPoint[] }) {
  const events = () =>
    props.points.flatMap((point) => point.events.map((text, index) => ({ key: `${point.round}-${index}`, point, text })));
  return (
    <If when={events().length > 0}>
      <View class="max-w-[760px] gap-1.5">
        <Each of={events()} key={(event) => event.key}>
          {(event) => (
            <View class="flex-row gap-2.5">
              <NewsDot class="mt-1.5" />
              <Text class="flex-1 text-sm leading-5 text-muted-foreground">
                <Text class="font-medium text-foreground">{`${pointName(event().point)}: `}</Text>
                {event().text}
              </Text>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}

function OpinionTable(props: { points: OpinionPoint[] }) {
  const missing = () => props.points.some(({ responses }) => hasLeftOut(responses));
  return (
    <DataTable label="Opinion over rounds">
      <TableLine head>
        <HeadCell class="flex-1">Point</HeadCell>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band) => (
            <HeadCell width={132} align="right">
              {bandNames[band()]}
            </HeadCell>
          )}
        </Each>
        <If when={missing()}>
          <HeadCell width={64} align="right">Left out</HeadCell>
        </If>
      </TableLine>
      <Each of={props.points} key={(point) => `${point.stage}-${point.round}`}>
        {(point) => (
          <TableLine>
            <Cell class="flex-1">{pointName(point())}</Cell>
            <Each of={[...bandOrder]} key={(band) => band}>
              {(band) => (
                <View class="flex-row items-center justify-end gap-2" style={{ width: grown(132) }}>
                  <BandMark band={band()} />
                  <Text class="text-sm tabular-nums text-foreground">{shareText(point().bands[band()])}</Text>
                </View>
              )}
            </Each>
            <If when={missing()}>
              <Cell width={64} align="right">{whole(leftOut(point().responses))}</Cell>
            </If>
          </TableLine>
        )}
      </Each>
    </DataTable>
  );
}

export function Opinion(props: { results: Results }) {
  const asTable = signal(false);
  const points = () => props.results.opinion;
  return (
    <If
      when={points().length > 1}
      else={
        <If when={points().length === 1}>
          <Detail>
            <StackedBar bands={points()[0].bands} label={opinionSummary(points())} />
          </Detail>
        </If>
      }
    >
      <Detail
        action={
          <Button
            label={asTable() ? "Show as chart" : "Show as table"}
            look="quiet"
            flush="end"
            onPress={() => asTable.set(!asTable())}
          />
        }
      >
        <If when={asTable()} else={<OpinionChart points={points()} />}>
          <OpinionTable points={points()} />
        </If>
        <EventList points={points()} />
        <LeftOutLine responses={ifInDoubt(props.results.support.responses)} form="parts" legend />
      </Detail>
    </If>
  );
}
