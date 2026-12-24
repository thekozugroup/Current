import { Text, View } from "nsh";
import type { Results } from "../../../api/types";
import { Button, captionText, counted } from "../../../ui";
import { ofTotal } from "../../../viz/format";
import { Bar, LeanTrack } from "../../../viz/marks";
import { warningsAbout } from "../words/checks";
import { Absent, Entry, QuoteText, Detail } from "./Detail";
import { Doubt } from "./Responses";

/** The reasons behind the numbers, from the posts. */
export function Themes(props: { results: Results; running: boolean; onShowPosts: (themeId: string) => void }) {
  const items = () => props.results.themes.items;
  const missing = () => props.results.reliability.warnings.find((warning) => warning.kind === "missingAnalysis");
  const reason = () => {
    if (props.running) return "Themes are written when a run finishes.";
    return missing()?.message ?? "The run ended before themes were written.";
  };
  return (
    <Detail>
      <Doubt warning={warningsAbout(props.results, "unsortedText")} />
      <If when={items().length > 0} else={<Absent>{reason()}</Absent>}>
        <View class="-mb-5">
          <Each of={items()} key={(theme) => theme.id}>
            {(theme, index) => (
              <Entry title={theme().title} detail={theme().summary} first={index() === 0}>
                <View class="flex-row flex-wrap items-center gap-x-8 gap-y-2">
                  <View class="flex-row items-center gap-2.5">
                    <Bar share={theme().authors.share} class="w-20" />
                    <Text class={`${captionText} tabular-nums text-muted-foreground`}>
                      {`${ofTotal(theme().authors)} people who posted`}
                    </Text>
                  </View>
                  <LeanTrack lean={theme().lean} inDoubt={theme().leanInDoubt} />
                </View>
                <Each of={theme().quotes.slice(0, 1)}>{(quote) => <QuoteText quote={quote()} />}</Each>
                <View class="items-start">
                  <Button label={`Show ${counted(theme().posts, "post", "posts")}`} spokenLabel={`Show ${counted(theme().posts, "post", "posts")} on ${theme().title}`} look="quiet" flush="start" onPress={() => props.onShowPosts(theme().id)} />
                </View>
              </Entry>
            )}
          </Each>
        </View>
      </If>
    </Detail>
  );
}
