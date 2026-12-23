import { Text } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon } from "./icon";
import { focusRing } from "./styles";
import { Tooltip } from "./tooltip";

export type ButtonLook = "primary" | "secondary" | "quiet" | "destructive";

const frames: Record<ButtonLook, string> = {
  primary: "bg-primary hover:bg-primary-hover active:bg-primary-active",
  secondary: "bg-secondary hover:bg-secondary-hover active:bg-secondary-active",
  quiet: "hover:bg-accent active:bg-accent-active",
  destructive: "bg-destructive hover:bg-destructive-hover active:bg-destructive-hover",
};
const inks: Record<ButtonLook, string> = {
  primary: "text-primary-foreground",
  secondary: "text-foreground",
  quiet: "text-foreground",
  destructive: "text-destructive-foreground",
};

/** A labelled action. One `primary` at most on a page. */
export function Button(props: {
  label: string;
  onPress: () => void;
  look?: ButtonLook;
  icon?: string;
  disabled?: boolean;
  busy?: boolean;
  /** 28 points, or 32 for the action a whole page leads to. */
  size?: "regular" | "large";
  /** Shown on hover and keyboard focus, such as why the button is disabled. */
  tooltip?: string;
  testID?: string;
}) {
  const look = () => props.look ?? "secondary";
  return (
    <BaseButton
      testID={props.testID}
      onPress={() => props.onPress()}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      tooltip={props.tooltip ? <Tooltip label={props.tooltip} placement="top" /> : undefined}
      class={`${props.size === "large" ? "h-8" : "h-7"} shrink-0 flex-row items-center justify-center gap-1.5 self-start rounded-(--radius-control) px-3 transition-all duration-[120ms] active:scale-[0.97] disabled:opacity-40 motion-reduce:transition-none motion-reduce:active:scale-100 ${focusRing} ${frames[look()]}`}
    >
      <If when={!!props.icon}>
        <Icon icon={props.icon!} class={inks[look()]} />
      </If>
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
}) {
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.label}
      onPress={() => props.onPress?.()}
      disabled={props.disabled}
      hasPopup={props.hasPopup}
      tooltip={<Tooltip label={props.label} shortcut={props.shortcut} />}
      class={`group shrink-0 items-center justify-center rounded-(--radius-control) transition-all duration-[120ms] hover:bg-accent active:scale-95 active:bg-accent-active aria-expanded:bg-accent disabled:opacity-40 motion-reduce:transition-none motion-reduce:active:scale-100 ${focusRing} ${props.size === "row" ? "size-6" : "size-7"}`}
    >
      <Icon icon={props.icon} class="text-muted-foreground group-hover:text-foreground" />
    </BaseButton>
  );
}
