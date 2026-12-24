import { signal, Text, View, type JSX, type ViewRef } from "nsh";
import { NumberInput, type NumberInputRef } from "nsh/base";
import { Minus, Plus } from "nsh-icon-lucide";
import { Field, type Focusable, spokenDescription, spokenState } from "./field";
import { exact } from "./numbers";
import { Icon } from "./icon";
import { fieldFill, fieldFrame, fieldStateWithin } from "./styles";
import { controlHeight, grown } from "./text-size";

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
  /** What screen readers say of the field while no hint is shown. */
  spokenHint?: string;
  error?: string;
  /** Draws the box as wrong without a message, where one message below stands for several fields. `spokenHint` says why. */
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
  const wrong = () => !!props.error || props.marked === true;
  const outside = (value: number | null): boolean =>
    value !== null && (value < (props.min ?? -Infinity) || value > (props.max ?? Infinity));
  /** The number as it was reported last. */
  let last: number | null = null;
  /** Whether a number out of range was taken to the nearest one in it, as happens when the field is left. */
  const held = signal(false);
  const change = (value: number | null): void => {
    held.set(outside(last) && (value === props.min || value === props.max));
    last = value;
    props.onChange(value);
  };
  /** The range, right after the field changed a number to fit it, so that the change does not go unexplained. */
  const hint = (): string | undefined =>
    held() && props.min !== undefined && props.max !== undefined
      ? `${exact(props.min)} to ${exact(props.max)}${props.unit ?? ""}`
      : props.hint;
  const description = () => spokenDescription({ error: props.error, hint: hint(), spokenHint: props.spokenHint });
  /** What describes the field to a screen reader: the runtime takes an element for it here, not a text. */
  const words = signal<ViewRef | null>(null);
  return (
    <Field label={props.label} hint={hint()} error={props.error} hideLabel={props.hideLabel} trailing={trailing}>
      <NumberInput
        ref={(field: NumberInputRef) => props.ref?.(field)}
        testID={props.testID}
        accessibilityLabel={props.label}
        accessibilityDescription={description()}
        accessibilityDescribedBy={description() ? words() : null}
        accessibilityState={spokenState(wrong())}
        value={props.value}
        onChange={({ value }) => change(value)}
        min={props.min}
        max={props.max}
        step={props.step}
        placeholder={props.placeholder}
        class={`flex-row items-center overflow-hidden ${fieldFrame} ${fill} ${fieldStateWithin(wrong())}`}
        style={{ width: grown(props.width ?? 120), height: controlHeight() }}
        inputClass={`h-full min-w-0 flex-1 text-sm tabular-nums text-foreground placeholder:text-subtle-foreground ${plain ? "px-2.5" : "text-center"}`}
        decrementButtonClass={plain ? "hidden" : stepButton}
        incrementButtonClass={plain ? "hidden" : stepButton}
        decrementButton={plain ? undefined : <Icon icon={Minus} size={14} />}
        incrementButton={plain ? undefined : <Icon icon={Plus} size={14} />}
        suffix={props.unit ? <Text class={`text-sm text-subtle-foreground ${plain ? "pr-2.5" : ""}`}>{props.unit}</Text> : undefined}
      />
      <View ref={(made: ViewRef) => words.set(made)} accessibilityLabel={description()} class="absolute size-px" />
    </Field>
  );
}
