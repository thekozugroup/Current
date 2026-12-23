import { View, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon } from "./icon";
import { Keycap } from "./keycap";
import { createCuts, Cut } from "./cut";
import { captionText, focusRingInside, washTransition } from "./styles";
import { grown } from "./text-size";
import { Tooltip } from "./tooltip";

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
  /** What screen readers call the row where the label leaves out what tells it from its neighbours. */
  spokenLabel?: string;
  /** Says that the row is an item of a list that a field controls, as in a search. */
  option?: boolean;
  /** A second line, such as the question a search found. */
  below?: string;
  onPress: () => void;
  testID?: string;
  ref?: (row: ViewRef) => void;
}) {
  const cuts = createCuts();
  return (
    <BaseButton
      ref={(row: ViewRef) => props.ref?.(row)}
      testID={props.testID}
      selected={props.selected}
      onPress={() => props.onPress()}
      role={props.option ? "option" : undefined}
      accessibilityLabel={props.spokenLabel ?? props.label}
      tooltip={cuts.texts() ? <Tooltip label={cuts.texts()} /> : undefined}
      class={`flex-row items-center gap-2 self-stretch px-2 ${rowSurface}`}
      style={{ height: grown(props.below ? 44 : 28) }}
    >
      <cuts.Provider value={cuts.report}>
        <If when={props.icon}>
          {(icon) => <Icon icon={icon()} class="text-muted-foreground group-selected:text-foreground" />}
        </If>
        <View class="min-w-0 flex-1 gap-0.5">
          <Cut class="text-sm text-foreground">{props.label}</Cut>
          <If when={!!props.below}>
            <Cut class={`${captionText} text-subtle-foreground group-selected:text-muted-foreground`}>{props.below ?? ""}</Cut>
          </If>
        </View>
        <If when={!!props.detail}>
          <Cut class={`max-w-[45%] ${captionText} text-subtle-foreground group-selected:text-muted-foreground`}>
            {props.detail ?? ""}
          </Cut>
        </If>
        <If when={props.shortcut}>
          {(keys) => (
            <View class="opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100">
              <Keycap keys={keys()} />
            </View>
          )}
        </If>
      </cuts.Provider>
    </BaseButton>
  );
}
