import { Text, View, type JSX } from "nsh";
import { captionText } from "./styles";

/** The name above a control. */
export function FieldLabel(props: { label: string }) {
  return <Text class="text-sm font-medium text-foreground">{props.label}</Text>;
}

/** The line under a control: what is wrong with it, else its hint, else nothing. */
export function FieldMessage(props: { error?: string; hint?: string }) {
  return (
    <If when={!!(props.error ?? props.hint)}>
      <Text class={`${captionText} ${props.error ? "text-destructive" : "text-subtle-foreground"}`}>
        {props.error ?? props.hint}
      </Text>
    </If>
  );
}

/** What a control says of itself on screen and to a screen reader. */
export interface FieldTexts {
  hint?: string;
  error?: string;
  /** Said by screen readers while there is no hint to see, for what the label alone does not tell someone who cannot see the form. */
  spokenHint?: string;
}

/** The description of a control for a screen reader: what the line under it says, else its spoken hint. */
export const spokenDescription = (texts: FieldTexts): string | undefined =>
  texts.error ?? texts.hint ?? texts.spokenHint;

/** Tells a screen reader that a control does not pass the form's checks. */
export const spokenState = (error: string | boolean | undefined): { invalid: boolean } => ({ invalid: !!error });

/** What a form moves the keyboard focus to, such as the first field with a problem. */
export interface Focusable {
  focus: () => void;
}

/** A control under its label and over its message. */
export function Field(props: {
  label: string;
  hint?: string;
  error?: string;
  /** What sits beside the control, on its line, such as a button that fills it. */
  trailing?: JSX.Element;
  /** Hides the label where a heading right above already says it. The control still needs its own name. */
  hideLabel?: boolean;
  children: JSX.Element;
}) {
  // Read once: reading a slot again would make what is in it again.
  const { trailing } = props;
  return (
    <View class="gap-1.5 self-stretch">
      <If when={!props.hideLabel}>
        <FieldLabel label={props.label} />
      </If>
      {trailing ? (
        <View class="flex-row items-center gap-2">
          {props.children}
          {trailing}
        </View>
      ) : (
        props.children
      )}
      <FieldMessage error={props.error} hint={props.hint} />
    </View>
  );
}
