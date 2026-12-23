import { Text, View, type InputRef } from "nsh";
import { Input as BaseInput } from "nsh/base";
import { fieldFrame } from "./styles";

/** A labelled text field, on one line or several. `error` replaces `hint` below it. */
export function Input(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit?: () => void;
  placeholder?: string;
  hint?: string;
  error?: string;
  /** The number of lines shown. More than one takes line breaks and scrolls past them. */
  lines?: number;
  disabled?: boolean;
  masked?: boolean;
  autoFocus?: boolean;
  /** Selects what is there as the field takes the focus, to type over it. */
  selectOnFocus?: boolean;
  /** Hides the label where a heading right above already says it. Screen readers still hear it. */
  hideLabel?: boolean;
  testID?: string;
  ref?: (input: InputRef) => void;
}) {
  const lines = () => props.lines ?? 1;
  const multiline = lines() > 1;
  return (
    <View class="gap-1.5 self-stretch">
      <If when={!props.hideLabel}>
        <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      </If>
      <BaseInput
        ref={(input: InputRef) => props.ref?.(input)}
        testID={props.testID}
        accessibilityLabel={props.label}
        accessibilityDescription={props.error ?? props.hint}
        value={props.value}
        onChange={({ value }) => props.onChange(value)}
        onSubmit={() => props.onSubmit?.()}
        placeholder={props.placeholder}
        multiline={multiline}
        disabled={props.disabled}
        masked={props.masked}
        autoFocus={props.autoFocus}
        selectTextOnFocus={props.selectOnFocus}
        class={`px-2.5 text-sm text-foreground placeholder:text-subtle-foreground focus:border-ring ${fieldFrame} ${multiline ? "py-1.5" : "h-7"} ${props.error ? "border-destructive" : ""}`}
        style={multiline ? { height: lines() * 16 + 14 } : undefined}
      />
      <If when={!!(props.error ?? props.hint)}>
        <Text class={`text-xs ${props.error ? "text-destructive" : "text-subtle-foreground"}`}>
          {props.error ?? props.hint}
        </Text>
      </If>
    </View>
  );
}
