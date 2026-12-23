import { Text, View } from "nsh";
import { CircleAlert } from "nsh-icon-lucide";
import type { Results, Simulation } from "../../../api/types";
import { captionText, Icon, Notice, RoundTicks, counted, RemoteText } from "../../../ui";
import { nobodyClear } from "../dashboard/readings";
import { duration, phaseText } from "../../../viz/format";

/** How far a run is, over the numbers it has so far. */
export function Running(props: { simulation: Simulation; plannedCalls: number | null; partial: boolean }) {
  const progress = () => props.simulation.progress;
  const calls = () => {
    const { calls: made, durationMs } = props.simulation.usage;
    if (made === 0) return "No model calls counted yet";
    const planned = props.plannedCalls === null ? "" : ` of about ${Math.max(props.plannedCalls, made)}`;
    return `${made}${planned} model calls · ${duration(durationMs)}`;
  };
  return (
    <View class="gap-3 border-b border-border pb-6">
      <View class="flex-row flex-wrap items-center gap-x-4 gap-y-2">
        <Text accessibilityLiveRegion="polite" class="text-base font-semibold text-foreground">
          {phaseText(progress())}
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
          class="h-1 w-full rounded-full bg-primary transition-transform duration-[240ms] motion-reduce:transition-none"
          style={{ transform: `translateX(${(progress().fraction - 1) * 100}%)` }}
        />
      </View>
      <Text class={`${captionText} text-muted-foreground`}>
        {props.partial
          ? "The numbers below are partial. They change until the run finishes."
          : "The first numbers appear when everyone has given a first answer."}
      </Text>
    </View>
  );
}

const SHOWN_DOUBTS = 3;

/** The questions whose missing answers could change what the numbers below say, in the core's words. */
export function Doubts(props: { results: Results | null }) {
  const doubts = () => (props.results?.reliability.warnings ?? []).filter(({ kind }) => kind === "missingAnswers");
  const rest = () => doubts().length - SHOWN_DOUBTS;
  const none = () => props.results !== null && nobodyClear(props.results);
  return (
    <If
      when={doubts().length > 0 && !none()}
      else={
        <If when={none()}>
          <View testID="doubts">
            <Notice tone="warning" message="Nobody gave a clear answer to any question, so there are no results." />
          </View>
        </If>
      }
    >
      <View class="gap-2" testID="doubts">
        <Each of={doubts().slice(0, SHOWN_DOUBTS)} key={(warning) => warning.outcomeId ?? "statement"}>
          {(warning) => <Notice tone="warning" message={warning().message} />}
        </Each>
        <If when={rest() > 0}>
          <Text class="pl-6 text-sm text-muted-foreground">
            {`${counted(rest(), "more question has", "more questions have")} missing answers. Checks lists them.`}
          </Text>
        </If>
      </View>
    </If>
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
          <View class="pt-1.5"><RemoteText text={props.simulation.remoteText} /></View>
        </If>
      </View>
    </View>
  );
}
