import { View } from "nsh";
import { roundName } from "../../../../viz/format";
import { reasonText } from "../../words/drew";
import { reasonFor } from "../../words/run";
import { type FaceProps, Nothing } from "../parts";
import { QuoteLines } from "../QuoteLines";

export function PostsFace(props: FaceProps) {
  const posts = () => props.results.notablePosts;
  const large = () => props.widget.size === "large";
  return (
    <If when={posts().length > 0} else={<Nothing>{reasonFor("posts", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1">
        <Each of={posts().slice(0, large() ? 3 : 1)} key={(post) => post.postId}>
          {(post, index) => (
            <View class={large() ? (index() === 0 ? "pb-3" : "border-t border-border py-3") : "flex-1"}>
              <QuoteLines
                text={post().text}
                by={post().agentName}
                stance={post().stance}
                detail={`${roundName(post().round)}: ${reasonText(post())}`}
                lines={large() ? 3 : 4}
                grow={!large()}
              />
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
