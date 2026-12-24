import { Text, View, type JSX, type ViewRef } from "nsh";
import { Select as BaseSelect } from "nsh/base";
import { Check, ChevronsUpDown } from "nsh-icon-lucide";
import { Field, type Focusable, spokenDescription, spokenState } from "./field";
import { Icon } from "./icon";
import { fieldFill, fieldFrame, focusRing, popupHidden, popupInk, popupRow, popupSurface } from "./styles";
import { controlHeight } from "./text-size";

export interface Option<K extends string = string> {
  value: K;
  label: string;
  disabled?: boolean;
}

/** One of many. For two to four choices, use a `SegmentedControl`, which shows them all. */
export function Select<K extends string>(props: {
  label: string;
  options: Option<K>[];
  value: K | null;
  onChange: (value: K) => void;
  /** What the field says while nothing is chosen. */
  placeholder: string;
  hint?: string;
  /** What screen readers say of the field while no hint is shown. */
  spokenHint?: string;
  error?: string;
  /** Hides the label where a column's heading already says it. Screen readers still hear it. */
  hideLabel?: boolean;
  disabled?: boolean;
  /** What sits beside the field, such as a button for what is chosen. */
  trailing?: JSX.Element;
  testID?: string;
  ref?: (field: Focusable) => void;
}) {
  const { trailing } = props;
  const fill = fieldFill();
  const chosen = () => props.options.find((o) => o.value === props.value);
  return (
    <Field label={props.label} hint={props.hint} error={props.error} hideLabel={props.hideLabel} trailing={trailing}>
      <BaseSelect
        testID={props.testID}
        class={trailing ? "min-w-0 flex-1" : undefined}
        items={props.options.map((o) => ({ value: o.value, title: o.label, disabled: o.disabled }))}
        value={props.value}
        onChange={({ value }) => {
          if (value !== null) props.onChange(value as K);
        }}
        placeholder={props.placeholder}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        accessibilityDescription={spokenDescription(props)}
        accessibilityState={spokenState(props.error)}
        presentation="popover"
        offset={4}
        margin={8}
        popupClass={popupSurface}
        popupStartingClass={popupHidden}
        itemClass={popupRow}
        itemStyle={{ height: controlHeight() }}
        renderItem={(item) => (
          <View class="flex-1 flex-row items-center gap-2">
            <Text class={`flex-1 text-sm text-popover-foreground ${popupInk}`} style={{ numberOfLines: 1 }}>
              {item.title}
            </Text>
            <View class="opacity-0 group-selected:opacity-100">
              <Icon icon={Check} class={`text-foreground ${popupInk}`} />
            </View>
          </View>
        )}
        trigger={
          <View
            ref={(trigger: ViewRef) => props.ref?.(trigger)}
            class={`flex-row items-center gap-2 pl-2.5 pr-1.5 hover:bg-secondary active:bg-secondary-hover ${fieldFrame} ${fill} ${focusRing} ${props.error ? "border-destructive" : ""}`}
            style={{ height: controlHeight() }}
          >
            <Text
              class={`flex-1 text-sm ${chosen() ? "text-foreground" : "text-subtle-foreground"}`}
              style={{ numberOfLines: 1 }}
            >
              {chosen()?.label ?? props.placeholder}
            </Text>
            <Icon icon={ChevronsUpDown} size={14} />
          </View>
        }
      />
    </Field>
  );
}
