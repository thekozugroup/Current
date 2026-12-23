import { Text, View } from "nsh";
import type { Voice } from "../../../../api/types";
import { captionText } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { percent, positionNames, positionOf, whole } from "../../../../viz/format";
import { StanceMark } from "../../../../viz/marks";
import { type FaceProps, Foot, Nothing } from "../parts";
import { asOf, reasonFor, weightedShare } from "../readings";

const responsesTo = ({ replies, agrees, disagrees }: Voice): number => replies + agrees + disagrees;

export function VoicesFace(props: FaceProps) {
  const top = () => props.results.voices.top;
  const large = () => props.widget.size === "large";
  const together = () => top().reduce((sum, { share }) => sum + share, 0);
  return (
    <If when={top().length > 0} else={<Nothing>{reasonFor("voices", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1 justify-between">
        <View class={large() ? "gap-3.5" : "gap-2.5"}>
          <Each of={top().slice(0, large() ? 6 : 3)} key={(voice) => voice.agentId}>
            {(voice) => (
              <View class="flex-row items-center gap-2">
                <View class="size-[9px]"><StanceMark stance={voice().stance} /></View>
                <View class="min-w-0 flex-1">
                  <Cut class="text-sm text-foreground">{voice().name}</Cut>
                  <If when={large()}>
                    <Cut class={`${captionText} text-muted-foreground`}>{voice().occupation}</Cut>
                  </If>
                </View>
                <Text class={`${captionText} text-muted-foreground`}>{positionNames[positionOf(voice().stance)]}</Text>
                <Text class="w-[62px] text-right text-sm tabular-nums text-foreground">
                  {`${percent(voice().share)} \u00b7 ${whole(responsesTo(voice()))}`}
                </Text>
              </View>
            )}
          </Each>
        </View>
        <Foot>
          {large()
            ? `Together ${percent(together())}. ${weightedShare}, and number`
            : (asOf(props.simulation, props.results) ?? `${weightedShare}, and their number`)}
        </Foot>
      </View>
    </If>
  );
}

