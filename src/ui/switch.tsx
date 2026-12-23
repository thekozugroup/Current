import { Text, View } from "nsh";
import { Switch as BaseSwitch } from "nsh/base";
import { captionText, focusRing, turning } from "./styles";

/** A setting that takes effect at once. The label and its hint lead, the switch ends the row. */
export function Switch(props: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <View class="flex-row items-center gap-4 self-stretch">
      <View class="flex-1 gap-0.5">
        <Text class="text-sm text-foreground">{props.label}</Text>
        <If when={!!props.hint}>
          <Text class={`${captionText} text-subtle-foreground`}>{props.hint}</Text>
        </If>
      </View>
      <BaseSwitch
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        hitSlop={6}
        onChange={({ checked }) => props.onChange(checked)}
        class={`rounded-full disabled:opacity-40 ${focusRing}`}
        trackClass={`h-5 w-9 rounded-full bg-track p-0.5 transition-colors ${turning} checked:bg-primary`}
        thumbClass={`size-4 rounded-full bg-thumb shadow-sm transition-transform ${turning} checked:translate-x-4`}
      />
    </View>
  );
}
