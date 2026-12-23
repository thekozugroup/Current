import { Text, type JSX } from "nsh";
import { NumberInput, type NumberInputRef } from "nsh/base";
import { Minus, Plus } from "nsh-icon-lucide";
import { Field, type Focusable } from "./field";
import { Icon } from "./icon";
import { fieldFill, fieldFrame, fieldStateWithin } from "./styles";

const stepButton =
  "group w-7 items-center justify-center enabled:hover:bg-secondary active:bg-secondary-hover disabled:opacity-40";

/** A number that is typed or stepped, with a minus and a plus unless `plain`. */
export function NumberField(props: {
  label: string;
  value: number | null;
  onChange: (value: number | null) => void;
  min?: number;
  max?: number;
  step?: number;
  /** What the number counts, after it: "%". */
  unit?: string;
  placeholder?: string;
  hint?: string;
  error?: string;
  /** Draws the box as wrong without a message, where one message below stands for several fields. */
  marked?: boolean;
  hideLabel?: boolean;
  /** Leaves the buttons out, for a narrow column. The arrow keys still step. */
  plain?: boolean;
  /** The width of the box, in points. */
  width?: number;
  /** What sits beside the box, such as a drawing of the number. */
  trailing?: JSX.Element;
  testID?: string;
  ref?: (field: Focusable) => void;
}) {
  const plain = props.plain === true;
  const { trailing } = props;
  const fill = fieldFill();
  return (
    <Field label={props.label} hint={props.hint} error={props.error} hideLabel={props.hideLabel} trailing={trailing}>
      <NumberInput
        ref={(field: NumberInputRef) => props.ref?.(field)}
        testID={props.testID}
        accessibilityLabel={props.label}
        accessibilityDescription={props.error ?? props.hint}
        value={props.value}
        onChange={({ value }) => props.onChange(value)}
        min={props.min}
        max={props.max}
        step={props.step}
        placeholder={props.placeholder}
        class={`h-7 flex-row items-center overflow-hidden ${fieldFrame} ${fill} ${fieldStateWithin(!!props.error || props.marked === true)}`}
        style={{ width: props.width ?? 120 }}
        inputClass={`h-full min-w-0 flex-1 text-sm tabular-nums text-foreground placeholder:text-subtle-foreground ${plain ? "px-2.5" : "text-center"}`}
        decrementButtonClass={plain ? "hidden" : stepButton}
        incrementButtonClass={plain ? "hidden" : stepButton}
        decrementButton={plain ? undefined : <Icon icon={Minus} size={14} />}
        incrementButton={plain ? undefined : <Icon icon={Plus} size={14} />}
        suffix={props.unit ? <Text class={`text-sm text-subtle-foreground ${plain ? "pr-2.5" : ""}`}>{props.unit}</Text> : undefined}
      />
    </Field>
  );
}
