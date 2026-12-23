import { View } from "nsh";
import type { Progress, SimulationStatus } from "../api/types";

/** What each status is called. */
export const statusNames: Record<SimulationStatus, string> = {
  draft: "Not run yet",
  running: "Running",
  completed: "Completed",
  failed: "Failed",
  cancelled: "Cancelled",
};

const dots: Record<SimulationStatus, string> = {
  draft: "border border-subtle-foreground",
  running: "bg-primary",
  completed: "bg-subtle-foreground",
  failed: "bg-destructive",
  cancelled: "border border-warning",
};

/** A simulation's status as a dot: hollow before or without a result, filled once there is one. */
export function StatusDot(props: { status: SimulationStatus }) {
  return (
    <View
      role="image"
      accessibilityLabel={statusNames[props.status]}
      class={`size-[7px] shrink-0 rounded-full ${dots[props.status]}`}
    />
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
