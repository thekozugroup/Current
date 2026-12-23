import { Text, View } from "nsh";
import { Checkbox as BaseCheckbox } from "nsh/base";
import { Check } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { fieldFill, focusRing } from "./styles";

/** One thing that is on or off among a form's fields. The box leads, its title follows, the hint is below the title. */
export function Checkbox(props: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  const fill = fieldFill();
  return (
    <View class="items-start">
      <BaseCheckbox
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        accessibilityDescription={props.hint}
        onChange={({ checked }) => props.onChange(checked)}
        class={`group min-h-6 flex-row items-center gap-2 rounded-(--radius-tick) disabled:opacity-40 ${focusRing}`}
        indicatorClass={`size-4 items-center justify-center rounded-(--radius-tick) border border-input ${fill} transition-colors duration-[120ms] checked:border-primary checked:bg-primary motion-reduce:transition-none`}
        indicator={
          <View class="opacity-0 group-checked:opacity-100">
            <Icon icon={Check} size={12} class="text-primary-foreground" />
          </View>
        }
      >
        <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      </BaseCheckbox>
      <If when={!!props.hint}>
        <Text class="pl-6 text-xs text-subtle-foreground">{props.hint}</Text>
      </If>
    </View>
  );
}
