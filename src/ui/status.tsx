import { View } from "nsh";
import { X } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { remoteSays } from "./remote-text";
import { steady } from "./styles";
import { Tooltip } from "./tooltip";
import { isGoing } from "../api/status";
import type { Progress, SimulationStatus } from "../api/types";

/** What each status is called, wherever a person reads it. */
export const statusNames: Record<SimulationStatus, string> = {
  draft: "Not run yet",
  running: "Running",
  completed: "Completed",
  failed: "Failed",
  cancelled: "Stopped",
};

/** What a run is called that is over while its end is not saved, though its status is still that it runs. */
export const notSavedYet = "Not saved yet";

/** The size of the mark, for a place that keeps its room without one. */
export const markSize = "size-[7px]";

/** A filled triangle, as on a play button. No other mark of a status or a view points to the side. */
const Going = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9" fill="currentColor"><path d="M1.8 1.1v6.8a.6.6 0 0 0 .9.5l5.6-3.4a.6.6 0 0 0 0-1L2.7.6a.6.6 0 0 0-.9.5z"/></svg>')}`;

const drawn: Partial<Record<SimulationStatus, string>> = {
  draft: `${markSize} rounded-full border border-subtle-foreground`,
  cancelled: "h-0.5 w-[7px] rounded-full bg-subtle-foreground",
};
/** Drawn like the ring of a draft, with corners. */
const unsaved = `${markSize} rounded-[1px] border border-subtle-foreground`;

/**
 * A simulation's status as a small mark, each with a shape of its own: hollow before a run, a triangle during one,
 * a dash for one that was stopped, a cross for one that failed and a square for one whose end is not saved yet. A completed simulation is the usual case and has
 * none. Resting the pointer on a mark says what it means.
 */
export function StatusDot(props: {
  status: SimulationStatus;
  /** The run is over while its end is not saved, though its status is still that it runs. */
  endUnsaved?: boolean;
  /** More about the status, on hover, such as why a run failed. */
  detail?: string | null;
  /** What the endpoint said about it, in its own words. */
  remoteText?: string | null;
}) {
  const name = () => (props.endUnsaved ? notSavedYet : statusNames[props.status]);
  const look = () => (props.endUnsaved ? unsaved : drawn[props.status]);
  /** The reason of a run that is not saved names that state itself, so it stands alone. */
  const says = () => (!props.detail ? name() : props.endUnsaved ? props.detail : `${name()}: ${props.detail}`);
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
          <If when={look()}>{(shape) => <View class={shape()} />}</If>
          <If when={isGoing(props)}>
            <Icon icon={Going} size={9} fixed class="-m-px text-control" />
          </If>
          <If when={props.status === "failed"}>
            <Icon icon={X} size={9} fixed class="-m-px text-destructive" />
          </If>
        </View>
      </If>
    </View>
  );
}

/**
 * The app's signature: one mark per round, tall and in the accent up to the round the run is on, short and grey
 * after it. Only for a simulation's progress or length.
 */
export function RoundTicks(props: { progress: Pick<Progress, "round" | "totalRounds">; size?: "row" | "page" }) {
  const marks = () => Array.from({ length: props.progress.totalRounds }, (_, index) => index);
  const large = () => props.size === "page";
  return (
    <View
      role="progressbar"
      accessibilityLabel={`Round ${props.progress.round} of ${props.progress.totalRounds}`}
      accessibilityValue={{ min: 0, max: props.progress.totalRounds, now: props.progress.round, text: `${props.progress.round} of ${props.progress.totalRounds}` }}
      class={`shrink-0 flex-row items-end ${large() ? "gap-1" : "gap-0.5"}`}
    >
      <Each of={marks()} key={(mark) => mark}>
        {(mark) => (
          <View
            class={`rounded-[1px] transition-colors ${steady} ${large() ? "w-[3px]" : "w-0.5"} ${mark() < props.progress.round ? `${large() ? "h-3" : "h-2"} bg-control` : `${large() ? "h-[7px]" : "h-[5px]"} bg-mark`}`}
          />
        )}
      </Each>
    </View>
  );
}
