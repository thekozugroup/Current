import { Text } from "nsh";
import { TriangleAlert } from "nsh-icon-lucide";
import type { Results, SegmentResult } from "../../../api/types";
import { changeText, grown, Icon } from "../../../ui";
import { Cell, DataTable, HeadCell, TableLine, WideCell } from "../../../viz/DataTable";
import { leftOutSentence, ofTotal, shareText } from "../../../viz/format";
import { SMALL_SEGMENT } from "../../../viz/limits";
import { Bar } from "../../../viz/marks";
import { feeling, noiseText } from "../words/reading";
import { isBeyondChance, maybeChance, noSegments, someMissing, widestGap } from "../words/segments";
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
    const { segments } = props.results;
    const gap = widestGap(segments);
    const doubted = segments.some(({ responses }) => responses.inDoubt);
    const changed = segments.filter(({ countsOnly }) => !countsOnly);
    return [
      small() ? `Segments under ${SMALL_SEGMENT} people show counts, not percentages.` : "",
      doubted ? someMissing : gap && !isBeyondChance(gap) ? maybeChance : "",
      noiseText(changed.map(({ name, supportChange, supportChangeBeyondNoise }) => ({ name, change: supportChange, beyondNoise: supportChangeBeyondNoise }))),
    ].filter(Boolean).join(" ");
  };
  return (
    <If when={props.results.segments.length > 1} else={<Absent>{`${noSegments}.`}</Absent>}>
      <Detail note={note()}>
        <DataTable label="Segments">
          <TableLine head>
            <HeadCell class="flex-1">Segment</HeadCell>
            <HeadCell width={52} align="right">People</HeadCell>
            <HeadCell class="w-[124px] pl-3 @[760px]:w-[212px]">Support</HeadCell>
            <If when={changes()}>
              <HeadCell width={84} align="right">Change</HeadCell>
            </If>
            <HeadCell width={64} align="right">Sentiment</HeadCell>
            <If when={choices()}>
              <HeadCell class="w-[120px] pl-3 @[760px]:w-[200px]">Top choice</HeadCell>
            </If>
          </TableLine>
          <Each of={props.results.segments} key={(segment) => segment.id}>
            {(segment) => (
              <TableLine>
                <Cell class="min-w-0 flex-1">{segment().name}</Cell>
                <Cell width={52} align="right">{String(segment().size)}</Cell>
                <WideCell class="w-[124px] pl-3 @[760px]:w-[212px]">
                  <Text style={{ width: grown(92) }} class="text-sm tabular-nums text-foreground">{supportOf(segment())}</Text>
                  <If when={segment().responses.inDoubt}>
                    <Icon icon={TriangleAlert} size={14} class="text-warning" label={leftOutSentence(segment().responses)} />
                  </If>
                  <If when={!segment().countsOnly}>
                    <Bar share={segment().bands.support.share} class="hidden w-[80px] @[760px]:flex" />
                  </If>
                </WideCell>
                <If when={changes()}>
                  <Cell width={84} align="right">{changeOf(segment())}</Cell>
                </If>
                <Cell width={64} align="right">{feeling(segment().sentiment)}</Cell>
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
