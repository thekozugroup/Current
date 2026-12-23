import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { Results, VoiceGap } from "../../../api/types";
import { captionText, percent } from "../../../ui";
import { focusRing } from "../../../ui/styles";
import { DataTable, TableLine } from "../../../viz/DataTable";
import { shareText } from "../../../viz/format";
import { StanceMark } from "../../../viz/marks";
import { readingWidth } from "../../../viz/styles";
import { drewText } from "../words/drew";
import { weightedShare } from "../words/readings";
import { Absent, Detail } from "./Detail";

const gapSentence = ({ posters, everyone }: VoiceGap): string =>
  `Support: ${shareText(posters)} among people who posted, ${shareText(everyone)} among everyone.`;

/** The people others reacted to most. */
export function Voices(props: { results: Results; missing: string; onShowPerson: (agentId: string) => void }) {
  const segmentName = (id: string | null) => props.results.segments.find((segment) => segment.id === id)?.name;
  return (
    <If when={props.results.voices.top.length > 0} else={<Absent>{props.missing}</Absent>}>
      <Detail note={`${weightedShare}. It measures attention, not persuasion.`}>
        <DataTable label="Leading voices">
          <Each of={props.results.voices.top} key={(voice) => voice.agentId}>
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
                  <Text class={`${captionText} text-muted-foreground`}>
                    {[voice().occupation, segmentName(voice().segmentId)].filter(Boolean).join(" · ")}
                  </Text>
                </View>
                <Text class={`${captionText} shrink-0 tabular-nums text-muted-foreground`}>
                  {drewText(voice(), " · ")}
                </Text>
                <Text class="w-10 shrink-0 text-right text-sm font-medium tabular-nums text-foreground">
                  {percent(voice().share)}
                </Text>
              </TableLine>
            )}
          </Each>
        </DataTable>
        <If when={props.results.voices.gap}>
          {(gap) => <Text class={`${readingWidth} text-sm leading-5 text-muted-foreground`}>{gapSentence(gap())}</Text>}
        </If>
      </Detail>
    </If>
  );
}
