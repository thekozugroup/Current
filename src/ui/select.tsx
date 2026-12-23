import { Text, View } from "nsh";
import { Select as BaseSelect } from "nsh/base";
import { Check, ChevronsUpDown } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { fieldFrame, focusRing, popupHidden, popupRow, popupSurface } from "./styles";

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
  disabled?: boolean;
  testID?: string;
}) {
  const chosen = () => props.options.find((o) => o.value === props.value);
  return (
    <View class="gap-1.5 self-stretch">
      <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      <BaseSelect
        testID={props.testID}
        items={props.options.map((o) => ({ value: o.value, title: o.label, disabled: o.disabled }))}
        value={props.value}
        onChange={({ value }) => {
          if (value !== null) props.onChange(value as K);
        }}
        placeholder={props.placeholder}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        presentation="popover"
        offset={4}
        margin={8}
        popupClass={popupSurface}
        popupStartingClass={popupHidden}
        popupEndingClass={popupHidden}
        itemClass={popupRow}
        renderItem={(item) => (
          <View class="flex-1 flex-row items-center gap-2">
            <Text class="flex-1 text-sm text-popover-foreground" style={{ numberOfLines: 1 }}>
              {item.title}
            </Text>
            <View class="opacity-0 group-selected:opacity-100">
              <Icon icon={Check} class="text-foreground" />
            </View>
          </View>
        )}
        trigger={
          <View
            class={`h-7 flex-row items-center gap-2 pl-2.5 pr-1.5 hover:bg-secondary active:bg-secondary-hover ${fieldFrame} ${focusRing}`}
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
    </View>
  );
}
