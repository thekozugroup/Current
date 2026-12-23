import { Text, View } from "nsh";
import type { Bin } from "../api/types";
import { exact, people } from "../ui";

const HEIGHT = 48;

/** What a column of a scale holds: "7", or "0.2 to 0.3". */
export const binName = (bin: Bin): string => (bin.from === bin.to ? exact(bin.from) : `${exact(bin.from)} to ${exact(bin.to)}`);

/** How many people gave each answer on a scale, with the scale's ends named under it. */
export function Histogram(props: { bins: Bin[]; minLabel: string; maxLabel: string }) {
  const most = () => Math.max(1, ...props.bins.map((bin) => bin.count));
  const summary = () =>
    props.bins
      .filter((bin) => bin.count > 0)
      .map((bin) => `${binName(bin)}: ${people(bin.count)}`)
      .join(", ");
  return (
    <View role="image" accessibilityLabel={`Answers. ${summary()}`} class="max-w-[360px] gap-1.5">
      <View class="flex-row items-end gap-0.5">
        <Each of={props.bins} key={(_, index) => index}>
          {(bin) => (
            <View class="flex-1 items-center gap-0.5">
              <Text class="text-xs tabular-nums text-muted-foreground">
                {bin().count > 0 ? String(bin().count) : ""}
              </Text>
              <View class="justify-end self-stretch border-b border-tick" style={{ height: HEIGHT }}>
                <View
                  class="rounded-t-(--radius-tick) bg-mark"
                  style={{ height: (bin().count / most()) * (HEIGHT - 1) }}
                />
              </View>
              <Text class="text-xs tabular-nums text-subtle-foreground">{exact(bin().from)}</Text>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row justify-between gap-4">
        <Text class="shrink text-xs text-subtle-foreground">{props.minLabel}</Text>
        <Text class="shrink text-right text-xs text-subtle-foreground">{props.maxLabel}</Text>
      </View>
    </View>
  );
}
