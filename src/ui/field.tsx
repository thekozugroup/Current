import { Text, View, type JSX } from "nsh";

/** The name above a control. */
export function FieldLabel(props: { label: string }) {
  return <Text class="text-sm font-medium text-foreground">{props.label}</Text>;
}

/** The line under a control: what is wrong with it, else its hint, else nothing. */
export function FieldMessage(props: { error?: string; hint?: string }) {
  return (
    <If when={!!(props.error ?? props.hint)}>
      <Text class={`text-xs ${props.error ? "text-destructive" : "text-subtle-foreground"}`}>
        {props.error ?? props.hint}
      </Text>
    </If>
  );
}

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
