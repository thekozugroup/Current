import { cleanup, effect, signal, Text, View } from "nsh";
import { Pause, Play } from "nsh-icon-lucide";
import type { GraphFrame } from "../../../api/types";
import { Cut, grown, IconButton } from "../../../ui";
import { focusRing, washTransition } from "../../../ui/styles";
import { bandOrder, pointName, type Position, positionNames } from "../../../viz/format";
import { BandMark, NewsDot } from "../../../viz/marks";

/** How long the player stays at each point, in milliseconds. */
const STEP_TIME = 1_200;

/** How wide the place of a point is to the pointer. Only with more points than the bar has room for is it less. */
const MARK = 24;

/** Moves through the run: play, or go to one of its points. */
export function Scrubber(props: { frames: GraphFrame[]; frame: number; onSelect: (index: number) => void }) {
  const playing = signal(false);
  const last = () => props.frames.length - 1;
  const now = () => props.frames[props.frame];
  const news = () => now().events.join(" ");
  const spoken = () => (news() === "" ? pointName(now()) : `${pointName(now())}, news: ${news()}`);
  /** How many people have each view. Those without a clear one are in no band. */
  const counts = (): { position: Position; count: number }[] => {
    const { bands, states } = now();
    const unclear = states.filter(({ stance }) => stance === null).length;
    return [
      ...bandOrder.map((band) => ({ position: band, count: bands[band].count })),
      ...(unclear > 0 ? [{ position: "unclear" as const, count: unclear }] : []),
    ];
  };
  effect(() => {
    if (!playing()) return;
    const next = props.frame + 1;
    const end = last();
    const timer = setTimeout(() => {
      props.onSelect(Math.min(next, end));
      if (next >= end) playing.set(false);
    }, STEP_TIME);
    cleanup(() => clearTimeout(timer));
  });
  const play = () => {
    if (!playing() && props.frame >= last()) props.onSelect(0);
    playing.set(!playing());
  };
  const go = (index: number) => {
    playing.set(false);
    props.onSelect(Math.max(0, Math.min(last(), index)));
  };
  return (
    <View class="flex-row items-center gap-3 border-t border-border pl-4 pr-6" style={{ height: grown(44) }}>
      <IconButton
        icon={playing() ? Pause : Play}
        label={playing() ? "Pause" : "Play the run"}
        disabled={props.frames.length < 2}
        onPress={play}
      />
      <View
        role="adjustable"
        accessibilityLabel="Point of the run"
        accessibilityValue={{ min: 0, max: last(), now: props.frame, text: spoken() }}
        accessibilityActions={[{ name: "increment" }, { name: "decrement" }]}
        onAccessibilityAction={({ actionName }) => go(props.frame + (actionName === "increment" ? 1 : -1))}
        testID="scrubber"
        focusable
        captureKeys={["left", "right", "home", "end"]}
        onKeyDown={({ key }) => {
          if (key === "ArrowLeft") go(props.frame - 1);
          if (key === "ArrowRight") go(props.frame + 1);
          if (key === "Home") go(0);
          if (key === "End") go(last());
        }}
        class={`min-w-0 flex-row items-center rounded-(--radius-tick) ${focusRing}`}
        style={{ flexGrow: 0, flexShrink: 1, flexBasis: props.frames.length * MARK }}
      >
        <Each of={props.frames} key={(frame) => `${frame.stage}-${frame.round}`}>
          {(frame, index) => (
            <View
              onPress={() => go(index())}
              focusable={false}
              testID={`frame-${index()}`}
              class="group h-7 min-w-0 flex-1 items-center justify-center"
            >
              <View
                class={`w-[3px] rounded-full ${washTransition} group-hover:h-4 ${index() === props.frame ? "h-4.5" : "h-3"} ${index() <= props.frame ? "bg-control" : "bg-mark"}`}
              />
              <If when={frame().events.length > 0}>
                <View class="absolute bottom-0 size-1 rounded-full bg-foreground" />
              </If>
            </View>
          )}
        </Each>
      </View>
      <Text style={{ width: grown(104) }} class="shrink-0 text-sm font-medium tabular-nums text-foreground" testID="frame-name">
        {pointName(now())}
      </Text>
      <View class="shrink-0 flex-row items-center gap-3">
        <Each of={counts()} key={({ position }) => position}>
          {(one) => (
            <View
              accessibilityLabel={`${positionNames[one().position]} ${one().count}`}
              class="flex-row items-center gap-1.5"
            >
              <BandMark band={one().position} />
              <Text class="text-sm tabular-nums text-muted-foreground">
                {`${one().count} ${positionNames[one().position].toLowerCase()}`}
              </Text>
            </View>
          )}
        </Each>
      </View>
      <View class="min-w-0 flex-1 flex-row items-center gap-1.5">
        <If when={news() !== ""}>
          <NewsDot />
          <Cut stop class="min-w-0 flex-1 text-sm text-muted-foreground">{`News: ${news()}`}</Cut>
        </If>
      </View>
    </View>
  );
}
