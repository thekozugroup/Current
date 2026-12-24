import { platform, Text, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon } from "./icon";
import { buttonFill, focusRing, quick } from "./styles";
import { controlHeight, grown } from "./text-size";
import { Tooltip } from "./tooltip";

export type ButtonLook = "primary" | "secondary" | "quiet" | "destructive";

const frames: Record<Exclude<ButtonLook, "secondary">, string> = {
  primary: "bg-primary hover:bg-primary-hover active:bg-primary-active",
  quiet: "hover:bg-accent active:bg-accent-active",
  destructive: "bg-destructive hover:bg-destructive-hover active:bg-destructive-hover",
};
const inks: Record<ButtonLook, string> = {
  primary: "text-primary-foreground",
  secondary: "text-foreground",
  quiet: "text-control group-hover:text-control-lit group-active:text-control-lit",
  destructive: "text-destructive-foreground",
};

/** macOS lists every shortcut in its menu bar. Windows and Linux show none for this app, so a control tells its own there. */
export const menuBar = platform.os === "macos";

/** Takes back the padding of a button at one edge. */
const flushed = { start: "-ml-3", end: "-mr-3" };

/** A labelled action. One `primary` at most on a page. A `quiet` one is its words alone, in the accent as links are. */
export function Button(props: {
  label: string;
  onPress: () => void;
  look?: ButtonLook;
  icon?: string;
  disabled?: boolean;
  busy?: boolean;
  /** 28 points, or 32 for the action a whole page leads to. */
  size?: "regular" | "large";
  /**
   * For a quiet button that stands alone in a column: puts its text on that edge of the column, with the area
   * that lights up reaching past it.
   */
  flush?: "start" | "end";
  /** What screen readers say where the label needs its row to make sense, such as "Add note to Start date". */
  spokenLabel?: string;
  /** Shown on hover and keyboard focus, such as why the button is disabled. */
  tooltip?: string;
  /** Its shortcut, as `keymap` writes it. Told on hover and keyboard focus where no menu bar tells it. */
  shortcut?: string;
  testID?: string;
  ref?: (button: ViewRef) => void;
}) {
  const look = () => props.look ?? "secondary";
  const secondary = buttonFill();
  const frame = () => {
    const now = look();
    return now === "secondary" ? secondary : frames[now];
  };
  const keys = () => (menuBar ? undefined : props.shortcut);
  const hint = () => props.tooltip ?? (keys() ? props.label : undefined);
  return (
    <BaseButton
      ref={(button: ViewRef) => props.ref?.(button)}
      testID={props.testID}
      accessibilityLabel={props.spokenLabel}
      onPress={() => props.onPress()}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      tooltip={hint() ? <Tooltip label={hint() ?? ""} shortcut={keys()} placement={props.tooltip ? "top" : "bottom"} /> : undefined}
      class={`group shrink-0 flex-row items-center justify-center gap-1.5 rounded-(--radius-control) px-3 transition-[background-color,transform,opacity] ${quick} active:scale-[0.97] disabled:opacity-40 motion-reduce:active:scale-100 ${props.flush ? flushed[props.flush] : ""} ${focusRing} ${frame()}`}
      style={{ height: props.size === "large" ? grown(32) : controlHeight() }}
    >
      <If when={props.icon}>{(icon) => <Icon icon={icon()} class={inks[look()]} />}</If>
      <Text class={`text-sm font-medium ${inks[look()]}`} style={{ numberOfLines: 1 }}>
        {props.label}
      </Text>
    </BaseButton>
  );
}

/** An action drawn as an icon. `label` is its tooltip and its name for screen readers. */
export function IconButton(props: {
  icon: string;
  label: string;
  onPress?: () => void;
  shortcut?: string;
  /** 28 points in a bar, 24 inside a row. */
  size?: "bar" | "row";
  disabled?: boolean;
  /** Set on a button that opens a menu. */
  hasPopup?: boolean;
  testID?: string;
  ref?: (button: ViewRef) => void;
}) {
  const side = () => (props.size === "row" ? grown(24) : controlHeight());
  return (
    <BaseButton
      ref={(button: ViewRef) => props.ref?.(button)}
      testID={props.testID}
      accessibilityLabel={props.label}
      onPress={() => props.onPress?.()}
      disabled={props.disabled}
      hasPopup={props.hasPopup}
      tooltip={<Tooltip label={props.label} shortcut={props.shortcut} />}
      class={`group shrink-0 items-center justify-center rounded-(--radius-control) transition-[background-color,transform,opacity] ${quick} hover:bg-accent active:scale-95 active:bg-accent-active aria-expanded:bg-accent disabled:opacity-40 motion-reduce:active:scale-100 ${focusRing}`}
      style={{ width: side(), height: side() }}
    >
      <Icon icon={props.icon} class="text-muted-foreground group-hover:text-foreground" />
    </BaseButton>
  );
}
