import { View } from "nsh";
import { Tooltip } from "./tooltip";
import type { Progress, SimulationStatus } from "../api/types";

/** What each status is called. */
export const statusNames: Record<SimulationStatus, string> = {
  draft: "Not run yet",
  running: "Running",
  completed: "Completed",
  failed: "Failed",
  cancelled: "Cancelled",
};

const marks: Record<Exclude<SimulationStatus, "completed">, string> = {
  draft: "size-[7px] rounded-full border border-subtle-foreground",
  running: "size-[7px] rounded-full bg-primary",
  failed: "size-[7px] rounded-full bg-destructive",
  cancelled: "h-0.5 w-[7px] rounded-full bg-subtle-foreground",
};

/**
 * A simulation's status as a small mark: hollow before a run, filled for one that failed, a dash for one that
 * was stopped. A completed simulation is the usual case and has none.
 */
export function StatusDot(props: {
  status: SimulationStatus;
  /** More about the status, on hover, such as why a run failed. */
  detail?: string | null;
}) {
  const mark = () => (props.status === "completed" ? null : marks[props.status]);
  return (
    <View class="size-[7px] shrink-0 items-center justify-center">
      <If when={mark()}>
        {(look) => (
          <View
            role="image"
            accessibilityLabel={props.detail ? `${statusNames[props.status]}: ${props.detail}` : statusNames[props.status]}
            tooltip={props.detail ? <Tooltip label={props.detail} placement="top" /> : undefined}
            class={look()}
          />
        )}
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
            class={`rounded-[1px] transition-colors duration-[240ms] motion-reduce:transition-none ${large() ? "h-3 w-[3px]" : "h-2 w-0.5"} ${mark() < props.progress.round ? "bg-primary" : "bg-tick"}`}
          />
        )}
      </Each>
    </View>
  );
}
