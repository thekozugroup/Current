import { Text, View } from "nsh";
import { CircleAlert } from "nsh-icon-lucide";
import type { ErrorReason, Results, Simulation } from "../../../api/types";
import { fromHere } from "../../../endpoints/testing";
import { openSetup } from "../../../state/router";
import { editEndpoint, providers } from "../../../state/providers";
import { Button, captionText, Icon, Notice, readingWidth, RemoteText, slideTransition } from "../../../ui";
import { phaseText } from "../../../viz/format";
import { nobodyClear, restText, silentQuestions, silentText, unusableBecause } from "../words/checks";
import { stoppedText, timeLeft } from "../words/run";

/** How far a run is, over the numbers it has so far. */
export function Running(props: { simulation: Simulation; plannedCalls: number | null; partial: boolean }) {
  return (
    <If when={props.simulation.endUnsaved} else={<Working {...props} />}>
      <Unsaved reason={props.simulation.error ?? ""} />
    </If>
  );
}

function Working(props: { simulation: Simulation; plannedCalls: number | null; partial: boolean }) {
  const progress = () => props.simulation.progress;
  /** Said once the first answers are in, as nothing before them tells how fast the endpoint is. */
  const left = () => (props.partial ? timeLeft(props.simulation, props.plannedCalls) : null);
  return (
    <View class="gap-3 border-b border-border pb-6">
      <View class="flex-row flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <Text accessibilityLiveRegion="polite" class="text-base font-semibold text-foreground">
          {phaseText(progress())}
        </Text>
        <If when={left()}>{(text) => <Text testID="time-left" class="text-sm tabular-nums text-muted-foreground">{text()}</Text>}</If>
      </View>
      <View
        role="progressbar"
        accessibilityLabel="Progress of the run"
        accessibilityValue={{ min: 0, max: 100, now: Math.round(progress().fraction * 100) }}
        class="h-1 overflow-hidden rounded-full bg-muted"
      >
        <View
          class={`h-1 w-full rounded-full bg-control ${slideTransition}`}
          style={{ transform: `translateX(${(progress().fraction - 1) * 100}%)` }}
        />
      </View>
      <Text class={`${captionText} text-muted-foreground`}>
        {props.partial
          ? "The numbers are partial until the run finishes."
          : "Numbers appear after the first answers."}
      </Text>
    </View>
  );
}

/** A run that is over while its end cannot be stored. It is no use to wait for more of it, or to stop it. */
function Unsaved(props: { reason: string }) {
  return (
    <View testID="end-not-saved" class="border-b border-border pb-5">
      <Notice tone="warning" live message={props.reason} />
    </View>
  );
}

const SHOWN_DOUBTS = 3;

/**
 * What to know before the numbers below, in the core's words: that they should not be used at all, and the questions
 * whose missing answers could change what they say.
 */
export function Doubts(props: { results: Results | null }) {
  const unusable = () => (props.results ? unusableBecause(props.results) : []);
  const all = () => (props.results?.reliability.warnings ?? []).filter(({ kind }) => kind === "missingAnswers");
  /** The questions without any clear answer, which are one line when there are several. */
  const silent = () => (props.results && unusable().length === 0 ? silentQuestions(props.results) : []);
  const doubts = () => (silent().length > 1 ? all().filter((warning) => !silent().includes(warning)) : all());
  /** Where nothing is to be used, one line about the questions is enough. */
  const listed = () => (unusable().length > 0 ? [] : doubts().slice(0, SHOWN_DOUBTS));
  const rest = () => doubts().slice(listed().length);
  const none = () => props.results !== null && nobodyClear(props.results);
  return (
    <If
      when={all().length + unusable().length > 0 && !none()}
      else={
        <If when={none()}>
          <View testID="doubts">
            <Notice tone="warning" message="Nobody gave a clear answer to any question, so there are no results." />
          </View>
        </If>
      }
    >
      <View class="gap-2" testID="doubts">
        <Each of={unusable()} key={({ kind }) => kind}>
          {(warning) => <Notice tone="danger" message={warning().message} />}
        </Each>
        <If when={silent().length > 1}>
          <Notice tone="warning" message={silentText(silent())} />
        </If>
        <Each of={listed()} key={(warning) => warning.outcomeId ?? "statement"}>
          {(warning) => <Notice tone="warning" message={warning().message} />}
        </Each>
        <If when={rest().length > 0}>
          <Text class="pl-6 text-sm text-muted-foreground">
            {restText(rest(), listed().length > 0)}
          </Text>
        </If>
      </View>
    </If>
  );
}

/** What went wrong, and what to do about it with the button “Edit endpoint…” under it. */
const besideButton = (failure: Parameters<typeof fromHere>[0]): string =>
  fromHere(failure, { key: "Choose Edit endpoint… to check the key", timeout: "Choose Edit endpoint… to raise the timeout, or pick a faster model" });

/** The failures that a change to the endpoint can put right. */
const ENDPOINT_CAUSES: readonly ErrorReason[] = ["key_rejected", "timeout", "endpoint_setup"];

/** Why a run ended early, what is left of it and what to do about it. The toolbar above it has “Run again…”. */
export function Ended(props: { simulation: Simulation; results: Results | null }) {
  const failed = () => props.simulation.status === "failed";
  /** The endpoint to change, when that can help and it is still there. */
  const endpoint = () => {
    const { errorReason, config } = props.simulation;
    return failed() && errorReason && ENDPOINT_CAUSES.includes(errorReason)
      ? providers().find(({ id }) => id === config.providerId)
      : undefined;
  };
  const reason = () => {
    if (failed()) {
      const { error, errorReason } = props.simulation;
      const message = error ?? "The run ended before it was complete.";
      return endpoint() ? besideButton({ message, reason: errorReason }) : message;
    }
    return props.results ? "The numbers below are partial." : "It had no answers yet.";
  };
  return (
    <View class="flex-row items-start gap-3 border-b border-border pb-5">
      <View class="pt-0.5">
        <Icon icon={CircleAlert} class={failed() ? "text-destructive" : "text-warning"} />
      </View>
      <View class={`${readingWidth} flex-1 gap-1`}>
        <Text role="header" class="text-base font-semibold text-foreground">
          {failed() ? "This run failed" : stoppedText(props.simulation, props.results)}
        </Text>
        <Text class="select-text text-sm leading-5 text-muted-foreground">{reason()}</Text>
        <If when={failed() && !!props.simulation.remoteText}>
          <View class="pt-1.5"><RemoteText text={props.simulation.remoteText} /></View>
        </If>
        <View class="flex-row gap-2 pt-2">
          <If when={endpoint()}>
            {(provider) => <Button label="Edit endpoint…" onPress={() => editEndpoint(provider())} />}
          </If>
          <Button
            label="Edit setup"
            onPress={() => openSetup(props.simulation.id)}
          />
        </View>
      </View>
    </View>
  );
}
