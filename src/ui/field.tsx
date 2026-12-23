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

/** A control under its label and over its message. */
export function Field(props: {
  label: string;
  hint?: string;
  error?: string;
  /** Hides the label where a heading right above already says it. The control still needs its own name. */
  hideLabel?: boolean;
  children: JSX.Element;
}) {
  return (
    <View class="gap-1.5 self-stretch">
      <If when={!props.hideLabel}>
        <FieldLabel label={props.label} />
      </If>
      {props.children}
      <FieldMessage error={props.error} hint={props.hint} />
    </View>
  );
}
