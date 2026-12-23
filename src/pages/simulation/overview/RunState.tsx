import { Text, View } from "nsh";
import { CircleAlert } from "nsh-icon-lucide";
import type { Simulation } from "../../../api/types";
import { Icon, RoundTicks } from "../../../ui";
import { duration, phaseNames } from "../../../viz/format";
import { EndpointWords } from "./Detail";

/** How far a run is, over the numbers it has so far. */
export function Running(props: { simulation: Simulation; plannedCalls: number | null; partial: boolean }) {
  const progress = () => props.simulation.progress;
  const calls = () => {
    const { calls: made, durationMs } = props.simulation.usage;
    const planned = props.plannedCalls === null ? "" : ` of about ${Math.max(props.plannedCalls, made)}`;
    return `${made}${planned} model calls · ${duration(durationMs)}`;
  };
  return (
    <View class="gap-3 border-b border-border pb-6">
      <View class="flex-row flex-wrap items-center gap-x-4 gap-y-2">
        <Text accessibilityLiveRegion="polite" class="text-base font-semibold text-foreground">
          {progress().message || phaseNames[progress().phase]}
        </Text>
        <RoundTicks size="page" progress={progress()} />
        <View class="flex-1" />
        <Text class="text-xs tabular-nums text-subtle-foreground">{calls()}</Text>
      </View>
      <View
        role="progressbar"
        accessibilityLabel="Progress of the run"
        accessibilityValue={{ min: 0, max: 100, now: Math.round(progress().fraction * 100) }}
        class="h-1 overflow-hidden rounded-full bg-muted"
      >
        <View
          class="h-1 rounded-full bg-primary transition-all duration-[240ms] motion-reduce:transition-none"
          style={{ width: `${progress().fraction * 100}%` }}
        />
      </View>
      <Text class="text-[12px] leading-[15px] text-muted-foreground">
        {props.partial
          ? "The numbers below are partial. They change until the run finishes."
          : "The first numbers appear when everyone has given a first answer."}
      </Text>
    </View>
  );
}

/** Why a run ended early, and what is left of it. The toolbar above it has Run again. */
export function Ended(props: { simulation: Simulation; partial: boolean }) {
  const failed = () => props.simulation.status === "failed";
  const reason = () => {
    const { round, totalRounds } = props.simulation.progress;
    if (failed()) return props.simulation.error ?? "The run ended before it was complete.";
    const kept = props.partial ? "What it collected is below." : "It had no answers yet.";
    const where = round > 0 ? ` after round ${round} of ${totalRounds}` : "";
    return `It was stopped${where}. ${kept}`;
  };
  return (
    <View class="flex-row items-start gap-3 border-b border-border pb-5">
      <View class="pt-0.5">
        <Icon icon={CircleAlert} class={failed() ? "text-destructive" : "text-warning"} />
      </View>
      <View class="max-w-[640px] flex-1 gap-1">
        <Text role="header" class="text-base font-semibold text-foreground">
          {failed() ? "This run failed" : "This run was stopped"}
        </Text>
        <Text class="select-text text-sm leading-5 text-muted-foreground">{reason()}</Text>
        <If when={failed() && !!props.simulation.remoteText}>
          <View class="pt-1.5"><EndpointWords text={props.simulation.remoteText} /></View>
        </If>
      </View>
    </View>
  );
}
