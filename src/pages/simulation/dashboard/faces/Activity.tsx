import { Text, View } from "nsh";
import { captionText } from "../../../../ui";
import { type FaceProps, SplitFace } from "../parts";

export function ActivityFace(props: FaceProps) {
  const rounds = () => props.results.engagement.rounds;
  const most = () => Math.max(1, ...rounds().map((round) => round.posts + round.replies));
  return (
    <SplitFace {...props}>
      {({ height }) => (
        <View
          role="image"
          accessibilityLabel={rounds().map((round) => `Round ${round.round}: ${round.posts} posts, ${round.replies} replies`).join(". ")}
          class="gap-1"
        >
          <View class="flex-row items-end gap-1 border-b border-tick" style={{ height: height - 38 }}>
            <Each of={rounds()} key={(round) => round.round}>
              {(round) => (
                <View class="flex-1 items-center gap-0.5">
                  <View class="w-full max-w-5 rounded-(--radius-tick) bg-tick" style={{ height: (round().replies / most()) * (height - 41) }} />
                  <View class="w-full max-w-5 rounded-t-(--radius-tick) bg-subtle-foreground" style={{ height: (round().posts / most()) * (height - 41) }} />
                </View>
              )}
            </Each>
          </View>
          <View class="flex-row justify-between">
            <Text class={`${captionText} text-muted-foreground`}>Round 1</Text>
            <If when={rounds().length > 1}>
              <Text class={`${captionText} tabular-nums text-muted-foreground`}>{`Round ${rounds().at(-1)!.round}`}</Text>
            </If>
          </View>
          <View class="flex-row items-center gap-1.5">
            <View class="size-2 rounded-(--radius-tick) bg-tick" />
            <Text class={`${captionText} text-muted-foreground`}>Replies</Text>
            <View class="ml-2 size-2 rounded-(--radius-tick) bg-subtle-foreground" />
            <Text class={`${captionText} text-muted-foreground`}>Posts</Text>
          </View>
        </View>
      )}
    </SplitFace>
  );
}

