import { Text, View } from "nsh";
import { grown } from "../ui";
import type { RoundActivity } from "../api/types";

const HEIGHT = 28;

const reactions = (round: RoundActivity): number => round.agrees + round.disagrees;
const kinds: { name: string; of: (round: RoundActivity) => number }[] = [
  { name: "Posts", of: (round) => round.posts },
  { name: "Replies", of: (round) => round.replies },
  { name: "Reactions", of: reactions },
];

/** What people did in each round: a row for posts, replies and reactions, on one scale. */
export function ActivityChart(props: { rounds: RoundActivity[] }) {
  const rounds = () => props.rounds;
  const most = () => Math.max(1, ...rounds().flatMap((round) => kinds.map((kind) => kind.of(round))));
  return (
    <View class="gap-2">
      <Each of={kinds} key={(kind) => kind.name}>
        {(kind) => (
          <View
            role="image"
            accessibilityLabel={`${kind().name} per round: ${rounds().map((round) => `round ${round.round}, ${kind().of(round)}`).join("; ")}`}
            class="flex-row items-end gap-4"
          >
            <Text class="text-sm text-muted-foreground" style={{ width: grown(72) }}>{kind().name}</Text>
            <Text style={{ width: grown(40) }} class="text-right text-sm font-medium tabular-nums text-foreground">
              {String(rounds().reduce((sum, round) => sum + kind().of(round), 0))}
            </Text>
            <View class="flex-1 flex-row gap-1">
              <Each of={rounds()} key={(round) => round.round}>
                {(round) => (
                  <View class="flex-1 gap-0.5">
                    <View class="items-center justify-end border-b border-tick" style={{ height: HEIGHT + grown(15) }}>
                      <Text class="text-xs tabular-nums text-muted-foreground">
                        {kind().of(round()) > 0 ? String(kind().of(round())) : ""}
                      </Text>
                      <View
                        class="w-1/2 max-w-6 rounded-t-(--radius-tick) bg-mark"
                        style={{ height: (kind().of(round()) / most()) * HEIGHT }}
                      />
                    </View>
                  </View>
                )}
              </Each>
            </View>
          </View>
        )}
      </Each>
      <View accessibilityElementsHidden class="flex-row gap-4">
        <Text class="text-xs text-subtle-foreground" style={{ width: grown(72) }}>Round</Text>
        <View style={{ width: grown(40) }} />
        <View class="flex-1 flex-row gap-1">
          <Each of={rounds()} key={(round) => round.round}>
            {(round) => (
              <Text class="flex-1 text-center text-xs tabular-nums text-subtle-foreground">
                {String(round().round)}
              </Text>
            )}
          </Each>
        </View>
      </View>
    </View>
  );
}
