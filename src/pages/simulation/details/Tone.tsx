import { Text, View } from "nsh";
import { grown } from "../../../ui";
import type { Results } from "../../../api/types";
import { emotionNames, nobodyFelt, shareText } from "../../../viz/format";
import { Bar } from "../../../viz/marks";
import { warningsAbout } from "../words/checks";
import { tonesOf } from "../words/moods";
import { Absent, Detail } from "./Detail";
import { Doubt, ResponseCounts } from "./Responses";

/** The emotions people reported, the most common first. */
export function Tone(props: { results: Results }) {
  const reported = () => tonesOf(props.results);
  return (
    <If when={reported().length > 0} else={<Absent>{`${nobodyFelt}.`}</Absent>}>
      <Detail>
        <Doubt warning={warningsAbout(props.results, "missingMood")} />
        <View class="gap-2.5">
          <Each of={reported()} key={(emotion) => emotion.emotion}>
            {(emotion) => (
              <View class="flex-row items-center gap-3">
                <Text style={{ width: grown(96) }} class="text-sm text-foreground">{emotionNames[emotion().emotion]}</Text>
                <Bar share={emotion().share.share} />
                <Text style={{ width: grown(104) }} class="text-right text-sm tabular-nums text-foreground">{shareText(emotion().share)}</Text>
              </View>
            )}
          </Each>
        </View>
        <ResponseCounts last={props.results.sentiment.emotionResponses} first={null} source={props.results.finalSource} as="one of the emotions" doubted={warningsAbout(props.results, "missingMood") !== undefined} />
      </Detail>
    </If>
  );
}
