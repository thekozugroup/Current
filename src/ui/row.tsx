import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon } from "./icon";
import { Keycap } from "./keycap";
import { focusRingInside, washTransition } from "./styles";

/** The surface of a pressable row in a list or a sidebar. */
export const rowSurface = `group rounded-(--radius-row) hover:bg-accent active:bg-accent-active selected:bg-selection ${washTransition} ${focusRingInside}`;

/** A one-line row that goes somewhere: an icon, a name, and the shortcut on hover or keyboard focus. */
export function Row(props: {
  label: string;
  icon?: string;
  selected?: boolean;
  shortcut?: string;
  /** Text at the end of the row, such as where a search result is. */
  detail?: string;
  /** A second line, such as the question a search found. */
  below?: string;
  onPress: () => void;
  testID?: string;
}) {
  return (
    <BaseButton
      testID={props.testID}
      selected={props.selected}
      onPress={() => props.onPress()}
      accessibilityLabel={props.label}
      class={`${props.below ? "h-11" : "h-7"} flex-row items-center gap-2 self-stretch px-2 ${rowSurface}`}
    >
      <If when={props.icon}>
        {(icon) => <Icon icon={icon()} class="text-muted-foreground group-selected:text-foreground" />}
      </If>
      <View class="min-w-0 flex-1 gap-0.5">
        <Text class="text-sm text-foreground" style={{ numberOfLines: 1 }}>
          {props.label}
        </Text>
        <If when={!!props.below}>
          <Text class="text-xs text-subtle-foreground group-selected:text-muted-foreground" style={{ numberOfLines: 1 }}>
            {props.below}
          </Text>
        </If>
      </View>
      <If when={!!props.detail}>
        <Text class="max-w-[45%] text-xs text-subtle-foreground group-selected:text-muted-foreground" style={{ numberOfLines: 1 }}>
          {props.detail}
        </Text>
      </If>
      <If when={props.shortcut}>
        {(keys) => (
          <View class="opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100">
            <Keycap keys={keys()} />
          </View>
        )}
      </If>
    </BaseButton>
  );
}
