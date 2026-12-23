import { Text, View, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { captionText, counted, createCuts, Cut } from "../../../ui";
import type { PostView } from "../../../api/types";
import { focusRing } from "../../../ui/styles";
import { roundName } from "../../../viz/format";
import { StanceMark } from "../../../viz/marks";

const received = ({ replies, agrees, disagrees }: PostView): string =>
  [
    replies > 0 ? counted(replies, "reply", "replies") : "",
    agrees > 0 ? counted(agrees, "agreement", "agreements") : "",
    disagrees > 0 ? counted(disagrees, "disagreement", "disagreements") : "",
  ]
    .filter(Boolean)
    .join(" · ");

const sentenceCase = (text: string): string => text[0].toUpperCase() + text.slice(1);

/** What someone wrote, what it answers, and what came back. */
export function PostRow(props: {
  post: PostView;
  /** Says when it was written, in a list over several rounds. */
  dated: boolean;
  /** Names its author, in a list of several people. `back` returns the focus to that name. */
  onSelectAuthor?: (agentId: string, back: () => void) => void;
}) {
  let author: ViewRef | undefined;
  const cuts = createCuts();
  const footer = () =>
    [props.dated ? sentenceCase(roundName(props.post.round)) : "", received(props.post)].filter(Boolean).join(" · ");
  return (
    <View class="gap-1 border-b border-border px-4 py-3">
      <View class="flex-row items-center gap-2">
        <StanceMark stance={props.post.stance} />
        <If
          when={!!props.onSelectAuthor}
          else={<Text class={`${captionText} text-muted-foreground`}>{sentenceCase(roundName(props.post.round))}</Text>}
        >
          <BaseButton
            accessibilityLabel={`Show ${props.post.agentName}`}
            ref={(view: ViewRef) => (author = view)}
            tooltip={cuts.tooltip()}
            onFocusIn={cuts.onFocusIn}
            onFocusOut={cuts.onFocusOut}
            onPress={() => props.onSelectAuthor?.(props.post.agentId, () => author?.focus())}
            class={`group min-h-6 min-w-0 shrink justify-center rounded-(--radius-tick) ${focusRing}`}
          >
            <cuts.Provider value={cuts.report}>
              <Cut class="text-sm font-medium text-foreground group-hover:underline">{props.post.agentName}</Cut>
            </cuts.Provider>
          </BaseButton>
          <Cut stop class="min-w-0 flex-1 text-xs text-subtle-foreground">{props.post.occupation}</Cut>
        </If>
      </View>
      <If when={props.post.parent}>
        {(parent) => <Cut stop class={`${captionText} text-subtle-foreground`}>{`To ${parent().agentName}: ${parent().excerpt}`}</Cut>}
      </If>
      <Text class="select-text text-sm leading-5 text-foreground">{props.post.content}</Text>
      <If when={footer() !== "" && (!!props.onSelectAuthor || received(props.post) !== "")}>
        <Text class="text-xs tabular-nums text-subtle-foreground">
          {props.onSelectAuthor ? footer() : received(props.post)}
        </Text>
      </If>
    </View>
  );
}
