import { Text, View } from "nsh";
import { captionText } from "../../../../ui";
import { captionLine, type FaceProps, SplitFace } from "../parts";

const GAP = 4;
/** The names of the rounds and the legend under the bars. */
const underBars = (): number => 2 * (GAP + captionLine());
/** The space in a full bar and the line it stands on. */
const IN_BAR = 3;

export function ActivityFace(props: FaceProps) {
  const rounds = () => props.results.engagement.rounds;
  const lastRound = () => (rounds().length > 1 ? rounds().at(-1) : undefined);
  const most = () => Math.max(1, ...rounds().map((round) => round.posts + round.replies));
  return (
    <SplitFace {...props}>
      {({ height }) => (
        <View
          role="image"
          accessibilityLabel={rounds().map((round) => `Round ${round.round}: ${round.posts} posts, ${round.replies} replies`).join(". ")}
          style={{ gap: GAP }}
        >
          <View class="flex-row items-end gap-1 border-b border-tick" style={{ height: height - underBars() }}>
            <Each of={rounds()} key={(round) => round.round}>
              {(round) => (
                <View class="flex-1 items-center gap-0.5">
                  <View class="w-full max-w-5 rounded-(--radius-tick) border-[1.5px] border-mark" style={{ height: (round().replies / most()) * (height - underBars() - IN_BAR) }} />
                  <View class="w-full max-w-5 rounded-t-(--radius-tick) bg-mark" style={{ height: (round().posts / most()) * (height - underBars() - IN_BAR) }} />
                </View>
              )}
            </Each>
          </View>
          <View class="flex-row justify-between">
            <Text class={`${captionText} text-muted-foreground`}>Round 1</Text>
            <If when={lastRound()}>
              {(last) => <Text class={`${captionText} tabular-nums text-muted-foreground`}>{`Round ${last().round}`}</Text>}
            </If>
          </View>
          <View class="flex-row items-center gap-1.5">
            <View class="size-2 rounded-(--radius-tick) border-[1.5px] border-mark" />
            <Text class={`${captionText} text-muted-foreground`}>Replies</Text>
            <View class="ml-2 size-2 rounded-(--radius-tick) bg-mark" />
            <Text class={`${captionText} text-muted-foreground`}>Posts</Text>
          </View>
        </View>
      )}
    </SplitFace>
  );
}

