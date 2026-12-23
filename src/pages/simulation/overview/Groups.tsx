import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { Results, SegmentResult, VoiceGap } from "../../../api/types";
import { ActivityChart } from "../../../viz/ActivityChart";
import { counted, ofTotal, percent, shareText, signed, signedPoints } from "../../../viz/format";
import { Bar, StanceMark } from "../../../viz/marks";
import { focusRing } from "../../../ui/styles";
import { Cell, DataTable, HeadCell, TableLine, WideCell } from "../../../viz/DataTable";
import { Absent, Detail } from "./Detail";

const supportOf = (segment: SegmentResult): string =>
  segment.countsOnly ? ofTotal(segment.bands.support) : shareText(segment.bands.support);

const changeOf = ({ countsOnly, supportChange }: SegmentResult): string =>
  countsOnly || supportChange === null ? "" : signedPoints(supportChange);

/** How the groups of the population differ. */
export function Segments(props: { results: Results }) {
  const small = () => props.results.segments.some((segment) => segment.countsOnly);
  const changes = () => props.results.segments.some((segment) => changeOf(segment) !== "");
  const choices = () => props.results.segments.some((segment) => segment.topDecision !== null);
  return (
    <If when={props.results.segments.length > 1} else={<Absent>This population is not divided into segments.</Absent>}>
      <Detail note={small() ? "Segments under 10 people show counts only: a percentage would say more than so few answers can." : undefined}
      >
        <DataTable label="Segments">
          <TableLine head>
            <HeadCell class="flex-1">Segment</HeadCell>
            <HeadCell class="w-[52px]" align="right">People</HeadCell>
            <HeadCell class="w-[124px] pl-3 @[760px]:w-[212px]">Support</HeadCell>
            <If when={changes()}>
              <HeadCell class="w-[52px]" align="right">Change</HeadCell>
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
                  <Cell class="w-[52px]" align="right">{changeOf(segment())}</Cell>
                </If>
                <Cell class="w-[64px]" align="right">{segment().sentiment === null ? "None" : signed(segment().sentiment!)}</Cell>
                <If when={choices()}>
                  <Cell class="w-[120px] pl-3 @[760px]:w-[200px]">{segment().topDecision?.option ?? "Tied"}</Cell>
                </If>
              </TableLine>
            )}
          </Each>
        </DataTable>
      </Detail>
    </If>
  );
}

function gapSentence({ posters, everyone, gap }: VoiceGap): string {
  const points = Math.round(gap * 100);
  const start = `Support among people who posted: ${shareText(posters)}. Among everyone: ${shareText(everyone)}.`;
  if (points === 0) return `${start} The people who spoke stood where everyone else did.`;
  return `${start} The people who spoke were ${counted(Math.abs(points), "point", "points")} ${points > 0 ? "more" : "less"} supportive.`;
}

/** The people others reacted to most. */
export function Voices(props: { results: Results; missing: string; onShowPerson: (agentId: string) => void }) {
  const segmentName = (id: string | null) => props.results.segments.find((segment) => segment.id === id)?.name;
  return (
    <If when={props.results.voices.top.length > 0} else={<Absent>{props.missing}</Absent>}>
      <Detail note="Measures attention, not persuasion.">
        <DataTable label="Who the discussion formed around">
          <Each of={props.results.voices.top.slice(0, 5)} key={(voice) => voice.agentId}>
            {(voice) => (
              <TableLine>
                <View class="size-[9px]">
                  <StanceMark stance={voice().stance} />
                </View>
                <View class="min-w-0 flex-1 gap-0.5">
                  <BaseButton
                    accessibilityLabel={`Show ${voice().name} in the simulation`}
                    onPress={() => props.onShowPerson(voice().agentId)}
                    class={`group min-h-6 justify-center self-start rounded-(--radius-tick) ${focusRing}`}
                  >
                    <Text class="text-sm font-medium text-foreground group-hover:underline">{voice().name}</Text>
                  </BaseButton>
                  <Text class="text-[12px] leading-[15px] text-muted-foreground">
                    {[voice().occupation, segmentName(voice().segmentId)].filter(Boolean).join(" · ")}
                  </Text>
                </View>
                <Text class="shrink-0 text-[12px] leading-[15px] tabular-nums text-muted-foreground">
                  {[
                    counted(voice().replies, "reply", "replies"),
                    counted(voice().agrees, "agreement", "agreements"),
                    counted(voice().disagrees, "disagreement", "disagreements"),
                  ].join(" · ")}
                </Text>
              </TableLine>
            )}
          </Each>
        </DataTable>
        <If when={props.results.voices.gap !== null}>
          <Text class="max-w-[640px] text-sm leading-5 text-muted-foreground">
            {gapSentence(props.results.voices.gap!)}
          </Text>
        </If>
      </Detail>
    </If>
  );
}

/** How much people did in each round. */
export function Activity(props: { results: Results; missing: string }) {
  const engagement = () => props.results.engagement;
  const firstAnswers = () => engagement().posts - engagement().rounds.reduce((sum, round) => sum + round.posts, 0);
  const notes = () => {
    const lines: string[] = [];
    const { participation } = engagement();
    if (participation !== null) {
      lines.push(`On average ${percent(participation)} of the people active in a round posted, replied or reacted.`);
    }
    if (firstAnswers() > 0) {
      lines.push(`The ${counted(firstAnswers(), "first answer", "first answers")} written before round 1 are not counted here.`);
    }
    return lines.join(" ");
  };
  return (
    <If when={engagement().rounds.length > 0} else={<Absent>{props.missing}</Absent>}>
      <Detail note={notes()}>
        <ActivityChart rounds={engagement().rounds} />
      </Detail>
    </If>
  );
}
