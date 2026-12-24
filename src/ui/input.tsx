import type { InputRef } from "nsh";
import { Input as BaseInput } from "nsh/base";
import { Field, spokenDescription, spokenState } from "./field";
import { fieldFill, fieldFrame, fieldState } from "./styles";
import { controlHeight, grown } from "./text-size";

/** A labelled text field, on one line or several. `error` replaces `hint` below it. */
export function Input(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit?: () => void;
  placeholder?: string;
  hint?: string;
  /** What screen readers say of the field while no hint is shown. */
  spokenHint?: string;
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
  /** What screen readers call the field where the label needs its row to make sense, such as "Name of factor 2". */
  spokenLabel?: string;
  /** Turns off the corrections and capitals of prose, for an address, a key or a name of a variable. */
  literal?: boolean;
  /** The field lost the keyboard focus. */
  onBlur?: () => void;
  testID?: string;
  ref?: (input: InputRef) => void;
}) {
  const lines = () => props.lines ?? 1;
  const multiline = lines() > 1;
  const fill = fieldFill();
  return (
    <Field label={props.label} hint={props.hint} error={props.error} hideLabel={props.hideLabel}>
      <BaseInput
        ref={(input: InputRef) => props.ref?.(input)}
        testID={props.testID}
        accessibilityLabel={props.spokenLabel ?? props.label}
        accessibilityDescription={spokenDescription(props)}
        accessibilityState={spokenState(props.error)}
        value={props.value}
        onChange={({ value }) => props.onChange(value)}
        onSubmit={() => props.onSubmit?.()}
        placeholder={props.placeholder}
        multiline={multiline}
        disabled={props.disabled}
        autoCorrect={!props.literal}
        autoCapitalize={props.literal ? "none" : "sentences"}
        onBlur={() => props.onBlur?.()}
        masked={props.masked}
        autoFocus={props.autoFocus}
        selectTextOnFocus={props.selectOnFocus}
        class={`px-2.5 text-sm text-foreground placeholder:text-subtle-foreground ${fieldFrame} ${fill} ${multiline ? "py-1.5" : ""} ${fieldState(!!props.error)}`}
        style={{ height: multiline ? grown(lines() * 16) + 14 : controlHeight() }}
      />
    </Field>
  );
}
