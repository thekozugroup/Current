import { View, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon } from "./icon";
import { Keycap } from "./keycap";
import { createCuts, Cut } from "./cut";
import { captionText, focusRingInside, washTransition } from "./styles";
import { controlHeight, grown } from "./text-size";

/** A pressable row, without what fills it while it is selected. */
const surface = `group rounded-(--radius-row) hover:bg-accent active:bg-accent-active ${focusRingInside}`;
/** The surface of a pressable row in a list or a sidebar. */
export const rowSurface = `${surface} selected:bg-selection ${washTransition}`;
/**
 * The same in a list that a field controls. Return takes the selected one, so the accent fills it, as in the menus and
 * in Spotlight. It moves with the arrow keys, at once.
 */
const optionSurface = `${surface} selected:bg-primary selected:hover:bg-primary`;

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
  /** The inks of its parts while it is selected. */
  const picked = (ink: string): string => (props.option ? "group-selected:text-primary-foreground" : ink);
  return (
    <BaseButton
      ref={(row: ViewRef) => props.ref?.(row)}
      testID={props.testID}
      selected={props.selected}
      onPress={() => props.onPress()}
      role={props.option ? "option" : undefined}
      accessibilityLabel={props.spokenLabel ?? props.label}
      tooltip={cuts.tooltip()}
      onFocusIn={cuts.onFocusIn}
      onFocusOut={cuts.onFocusOut}
      class={`flex-row items-center gap-2 self-stretch px-2 ${props.option ? optionSurface : rowSurface}`}
      style={{ height: props.below ? grown(44) : controlHeight() }}
    >
      <cuts.Provider value={cuts.report}>
        <If when={props.icon}>
          {(icon) => <Icon icon={icon()} class={`text-muted-foreground ${picked("group-selected:text-foreground")}`} />}
        </If>
        <View class="min-w-0 flex-1 gap-0.5">
          <Cut class={`text-sm text-foreground ${picked("group-selected:font-medium")}`}>{props.label}</Cut>
          <If when={!!props.below}>
            <Cut class={`${captionText} text-subtle-foreground ${picked("group-selected:text-muted-foreground")}`}>{props.below ?? ""}</Cut>
          </If>
        </View>
        <If when={!!props.detail}>
          <Cut class={`max-w-[45%] ${captionText} text-subtle-foreground ${picked("group-selected:text-muted-foreground")}`}>
            {props.detail ?? ""}
          </Cut>
        </If>
        <If when={props.shortcut}>
          {(keys) => (
            <View class="hidden group-hover:flex group-focus-visible:flex">
              <Keycap keys={keys()} />
            </View>
          )}
        </If>
      </cuts.Provider>
    </BaseButton>
  );
}
