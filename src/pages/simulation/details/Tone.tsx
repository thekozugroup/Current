import { Text, View } from "nsh";
import type { Results } from "../../../api/types";
import { emotionNames, shareText } from "../../../viz/format";
import { Bar } from "../../../viz/marks";
import { readingWidth } from "../../../viz/styles";
import { tonesOf } from "../words/moods";
import { Detail } from "./Detail";

/** The emotions people reported, the most common first. */
export function Tone(props: { results: Results }) {
  const reported = () => tonesOf(props.results);
  return (
    <If when={reported().length > 0}>
      <Detail>
        <View class={`${readingWidth} gap-2.5`}>
          <Each of={reported()} key={(emotion) => emotion.emotion}>
            {(emotion) => (
              <View class="flex-row items-center gap-3">
                <Text class="w-[96px] text-sm text-foreground">{emotionNames[emotion().emotion]}</Text>
                <Bar share={emotion().share.share} />
                <Text class="w-[104px] text-sm tabular-nums text-foreground">{shareText(emotion().share)}</Text>
              </View>
            )}
          </Each>
        </View>
      </Detail>
    </If>
  );
}
