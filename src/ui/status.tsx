import { View } from "nsh";
import { X } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { remoteSays } from "./remote-text";
import { steady } from "./styles";
import { Tooltip } from "./tooltip";
import type { Progress, SimulationStatus } from "../api/types";

/** What each status is called, wherever a person reads it. */
export const statusNames: Record<SimulationStatus, string> = {
  draft: "Not run yet",
  running: "Running",
  completed: "Completed",
  failed: "Failed",
  cancelled: "Stopped",
};

/** The size of the mark, for a place that keeps its room without one. */
export const markSize = "size-[7px]";

const marks: Record<Exclude<SimulationStatus, "completed" | "failed">, string> = {
  draft: `${markSize} rounded-full border border-subtle-foreground`,
  running: `${markSize} rounded-full bg-primary`,
  cancelled: "h-0.5 w-[7px] rounded-full bg-subtle-foreground",
};

/**
 * A simulation's status as a small mark, each with a shape of its own: hollow before a run, filled during one, a
 * dash for one that was stopped and a cross for one that failed. A completed simulation is the usual case and has
 * none. Resting the pointer on a mark says what it means.
 */
export function StatusDot(props: {
  status: SimulationStatus;
  /** More about the status, on hover, such as why a run failed. */
  detail?: string | null;
  /** What the endpoint said about it, in its own words. */
  remoteText?: string | null;
}) {
  const look = () => (props.status === "completed" || props.status === "failed" ? "" : marks[props.status]);
  const says = () => (props.detail ? `${statusNames[props.status]}: ${props.detail}` : statusNames[props.status]);
  const note = () => (props.remoteText ? remoteSays(props.remoteText) : undefined);
  return (
    <View class={`${markSize} shrink-0 items-center justify-center`}>
      <If when={props.status !== "completed"}>
        <View
          role="image"
          accessibilityLabel={says()}
          accessibilityDescription={note()}
          tooltip={<Tooltip label={says()} note={note()} placement="top" />}
          class="-m-1 items-center justify-center p-1"
        >
          <If when={props.status !== "failed"} else={<Icon icon={X} size={9} class="-m-px text-destructive" />}>
            <View class={look()} />
          </If>
        </View>
      </If>
    </View>
  );
}

/**
 * The app's signature: one mark per round, filled up to the round the run is on. Only for a simulation's
 * progress or length.
 */
export function RoundTicks(props: { progress: Pick<Progress, "round" | "totalRounds">; size?: "row" | "page" }) {
  const marks = () => Array.from({ length: props.progress.totalRounds }, (_, index) => index);
  const large = () => props.size === "page";
  return (
    <View
      role="progressbar"
      accessibilityLabel={`Round ${props.progress.round} of ${props.progress.totalRounds}`}
      class={`shrink-0 flex-row items-center ${large() ? "gap-1" : "gap-0.5"}`}
    >
      <Each of={marks()} key={(mark) => mark}>
        {(mark) => (
          <View
            class={`rounded-[1px] transition-colors ${steady} ${large() ? "h-3 w-[3px]" : "h-2 w-0.5"} ${mark() < props.progress.round ? "bg-primary" : "bg-tick"}`}
          />
        )}
      </Each>
    </View>
  );
}
