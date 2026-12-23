import { Text, View } from "nsh";
import type { NotablePost } from "../../../api/types";
import { Button, captionText } from "../../../ui";
import { roundName } from "../../../viz/format";
import { StanceMark } from "../../../viz/marks";
import { drewText, reasonName } from "../words/drew";
import { Absent } from "./Detail";

/** The posts others responded to most, and what each stands out in. */
export function Posts(props: { posts: NotablePost[]; missing: string; onShowPerson: (agentId: string) => void }) {
  return (
    <If when={props.posts.length > 0} else={<Absent>{props.missing}</Absent>}>
      <View>
        <Each of={props.posts} key={(post) => post.postId}>
          {(post, index) => (
            <View class={`gap-1.5 py-4 ${index() === 0 ? "pt-0" : "border-t border-border"}`}>
              <If when={reasonName(post())}>
                {(reason) => <Text class={`${captionText} font-semibold text-muted-foreground`}>{reason()}</Text>}
              </If>
              <Text class="select-text text-sm leading-5 text-foreground">{`\u201c${post().text}\u201d`}</Text>
              <View class="flex-row items-center gap-1.5">
                <StanceMark stance={post().stance} />
                <Text class={`${captionText} min-w-0 flex-1 tabular-nums text-muted-foreground`}>
                  {`${post().agentName}, ${post().occupation.toLowerCase()}, ${roundName(post().round)} · ${drewText(post())}`}
                </Text>
                <Button label="Show person" spokenLabel={`Show ${post().agentName}, ${roundName(post().round).toLowerCase()}`} look="quiet" flush="end" onPress={() => props.onShowPerson(post().agentId)} />
              </View>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
