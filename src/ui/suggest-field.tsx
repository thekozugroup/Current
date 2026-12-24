import { computed, signal, Text, View, type JSX } from "nsh";
import { Combobox, type ComboboxRef } from "nsh/base";
import { Check, ChevronsUpDown } from "nsh-icon-lucide";
import { Field, type Focusable, spokenDescription, spokenState } from "./field";
import { Icon } from "./icon";
import { fieldFill, fieldFrame, fieldStateWithin, popupHidden, popupInk, popupRow, popupSurface } from "./styles";
import { controlHeight } from "./text-size";

/** The most suggestions in the list at once. Typing narrows them down. */
const MOST_SHOWN = 100;

/**
 * A text field with suggestions: what is typed counts as it is, and the list offers the known values that
 * contain it. For a model's name, which an endpoint may accept without listing it.
 */
export function SuggestField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  suggestions: string[];
  placeholder?: string;
  hint?: string;
  /** What screen readers say of the field while no hint is shown. */
  spokenHint?: string;
  error?: string;
  /** What the list says while there is nothing to suggest. */
  empty: string;
  /** What sits beside the field, such as the button that reads the suggestions. */
  trailing?: JSX.Element;
  testID?: string;
  ref?: (field: Focusable) => void;
}) {
  /** What is typed since the list opened, or `null` while the field shows its value. */
  const typed = signal<string | null>(null);
  const items = computed(() => {
    const query = (typed() ?? "").trim();
    const lower = query.toLowerCase();
    const known = props.suggestions.filter((one) => one.toLowerCase().includes(lower)).slice(0, MOST_SHOWN);
    // The value is always among the items, so that the field can show it.
    const own = query || props.value;
    return (own && !known.includes(own) ? [...known, own] : known).map((value) => ({ value, title: value }));
  });
  const { trailing } = props;
  const fill = fieldFill();
  const commit = (value: string) => {
    typed.set(null);
    if (value !== props.value) props.onChange(value);
  };
  return (
    <Field label={props.label} hint={props.hint} error={props.error} trailing={trailing}>
      <Combobox
        ref={(field: ComboboxRef) => props.ref?.(field)}
        testID={props.testID}
        inputTestID={props.testID ? `${props.testID}-input` : undefined}
        accessibilityLabel={props.label}
        accessibilityDescription={spokenDescription(props)}
        accessibilityState={spokenState(props.error)}
        items={items()}
        filterable={false}
        value={props.value ? [props.value] : []}
        onChange={({ value }) => commit(value[0] ?? "")}
        onQueryChange={({ query }) => typed.set(query)}
        onOpenChange={({ open }) => {
          const query = typed()?.trim();
          if (!open && query !== undefined) commit(query);
        }}
        placeholder={props.placeholder}
        presentation="popover"
        offset={4}
        margin={8}
        popupClass={popupSurface}
        popupStartingClass={popupHidden}
        listClass="max-h-[260px]"
        itemClass={popupRow}
        itemStyle={{ height: controlHeight() }}
        class={`flex-row items-center pr-1.5 ${trailing ? "min-w-0 flex-1" : "self-stretch"} ${fieldFrame} ${fill} ${fieldStateWithin(!!props.error)}`}
        style={{ height: controlHeight() }}
        inputClass="h-full min-w-0 flex-1 px-2.5 text-sm text-foreground placeholder:text-subtle-foreground"
        triggerButton={<Icon icon={ChevronsUpDown} size={14} />}
        empty={<Text class="px-2 py-1.5 text-sm text-subtle-foreground">{props.empty}</Text>}
        renderItem={(item) => (
          <View class="flex-1 flex-row items-center gap-2">
            <Text class={`min-w-0 flex-1 text-sm text-popover-foreground ${popupInk}`} style={{ numberOfLines: 1 }}>
              {props.suggestions.includes(item.value) ? item.title : `Use “${item.title}”`}
            </Text>
            <View class="opacity-0 group-selected:opacity-100">
              <Icon icon={Check} class={`text-foreground ${popupInk}`} />
            </View>
          </View>
        )}
      />
    </Field>
  );
}
