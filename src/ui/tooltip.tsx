import { platform, signal, Text, View } from "nsh";
import { Tooltip as BaseTooltip } from "nsh/base";
import { Keycap } from "./keycap";
import { quick } from "./styles";

/** What the pointer or the keyboard focus resting on a control tells: its name and shortcut. For `tooltip` props. */
export function Tooltip(props: {
  label: string;
  /** More on a line of its own. */
  note?: string;
  shortcut?: string;
  placement?: "top" | "bottom" | "left" | "right";
  /** Whether the keyboard focus is on the control. macOS opens no tooltip for it by itself, the other systems do. */
  focused?: boolean;
}) {
  const pointed = signal(false);
  return (
    <BaseTooltip
      open={platform.os === "macos" ? pointed() || props.focused === true : undefined}
      onOpenChange={({ open }) => pointed.set(open)}
      placement={props.placement ?? "bottom"}
      offset={6}
      margin={8}
      class={`flex-row items-center gap-2 rounded-(--radius-control) bg-tooltip px-2 py-1 transition-opacity ${quick}`}
      startingClass="opacity-0"
      endingClass="opacity-0"
    >
      <View class="max-w-[320px] shrink gap-1">
        <Text class="text-xs text-tooltip-foreground">{props.label}</Text>
        <If when={!!props.note}>
          <Text class="text-xs text-tooltip-foreground opacity-75">{props.note}</Text>
        </If>
      </View>
      <If when={props.shortcut}>{(keys) => <Keycap keys={keys()} class="text-tooltip-foreground opacity-75" />}</If>
    </BaseTooltip>
  );
}
