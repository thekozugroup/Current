import { Text } from "nsh";
import type { Results, SegmentResult } from "../../../api/types";
import { changeText } from "../../../ui";
import { Cell, DataTable, HeadCell, TableLine, WideCell } from "../../../viz/DataTable";
import { ofTotal, shareText } from "../../../viz/format";
import { SMALL_SEGMENT } from "../../../viz/limits";
import { Bar } from "../../../viz/marks";
import { feeling } from "../words/reading";
import { isBeyondChance, maybeChance, noSegments, widestGap } from "../words/segments";
import { Absent, Detail } from "./Detail";

const supportOf = (segment: SegmentResult): string =>
  segment.countsOnly ? ofTotal(segment.bands.support) : shareText(segment.bands.support);

const changeOf = ({ countsOnly, supportChange }: SegmentResult): string =>
  countsOnly || supportChange === null ? "" : changeText(supportChange);

/** What most of a segment chose for the first question with options, when that is one thing and anybody answered. */
function topChoiceOf({ decisions }: Results, { id, topDecision }: SegmentResult): string {
  if (topDecision) return topDecision.option;
  const asked = decisions.find((decision) => decision.kind === "choice");
  const answered = asked?.segments.find(({ segmentId }) => segmentId === id)?.total ?? 0;
  return answered > 0 ? "Tied" : "None";
}

/** How the groups of people differ. */
export function Segments(props: { results: Results }) {
  const small = () => props.results.segments.some((segment) => segment.countsOnly);
  const changes = () => props.results.segments.some((segment) => changeOf(segment) !== "");
  const choices = () => props.results.segments.some((segment) => segment.topDecision !== null);
  const note = () => {
    const gap = widestGap(props.results.segments);
    return [
      small() ? `Segments under ${SMALL_SEGMENT} people show counts, not percentages.` : "",
      gap && !isBeyondChance(gap) ? maybeChance : "",
    ].filter(Boolean).join(" ");
  };
  return (
    <If when={props.results.segments.length > 1} else={<Absent>{`${noSegments}.`}</Absent>}>
      <Detail note={note()}>
        <DataTable label="Segments">
          <TableLine head>
            <HeadCell class="flex-1">Segment</HeadCell>
            <HeadCell class="w-[52px]" align="right">People</HeadCell>
            <HeadCell class="w-[124px] pl-3 @[760px]:w-[212px]">Support</HeadCell>
            <If when={changes()}>
              <HeadCell class="w-[84px]" align="right">Change</HeadCell>
            </If>
            <HeadCell class="w-[64px]" align="right">Sentiment</HeadCell>
            <If when={choices()}>
              <HeadCell class="w-[120px] pl-3 @[760px]:w-[200px]">Top choice</HeadCell>
            </If>
          </TableLine>
          <Each of={props.results.segments} key={(segment) => segment.id}>
            {(segment) => (
              <TableLine>
                <Cell class="min-w-0 flex-1">{segment().name}</Cell>
                <Cell class="w-[52px]" align="right">{String(segment().size)}</Cell>
                <WideCell class="w-[124px] pl-3 @[760px]:w-[212px]">
                  <Text class="w-[92px] text-sm tabular-nums text-foreground">{supportOf(segment())}</Text>
                  <If when={!segment().countsOnly}>
                    <Bar share={segment().bands.support.share} class="hidden w-[80px] @[760px]:flex" />
                  </If>
                </WideCell>
                <If when={changes()}>
                  <Cell class="w-[84px]" align="right">{changeOf(segment())}</Cell>
                </If>
                <Cell class="w-[64px]" align="right">{feeling(segment().sentiment)}</Cell>
                <If when={choices()}>
                  <Cell class="w-[120px] pl-3 @[760px]:w-[200px]">{topChoiceOf(props.results, segment())}</Cell>
                </If>
              </TableLine>
            )}
          </Each>
        </DataTable>
      </Detail>
    </If>
  );
}
