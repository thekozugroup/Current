import { Text, View, type JSX } from "nsh";
import { CircleAlert, CircleCheck, TriangleAlert } from "nsh-icon-lucide";
import { Icon } from "./icon";

export type NoticeTone = "plain" | "success" | "warning" | "danger";

const marks: Record<Exclude<NoticeTone, "plain">, { icon: string; ink: string }> = {
  success: { icon: CircleCheck, ink: "text-success" },
  warning: { icon: TriangleAlert, ink: "text-warning" },
  danger: { icon: CircleAlert, ink: "text-destructive" },
};

/** One thing to know, on a line of its own with a mark for what kind of thing it is. */
export function Notice(props: {
  tone: NoticeTone;
  message: string;
  children?: JSX.Element;
  live?: boolean;
  /** Centres one line of text on the button beside it. */
  center?: boolean;
}) {
  const mark = () => (props.tone === "plain" ? null : marks[props.tone]);
  return (
    <View accessibilityLiveRegion={props.live ? "polite" : "none"} class={`flex-row gap-2 self-stretch ${props.center ? "items-center" : "items-start"}`}>
      <If when={mark()}>{(shown) => <Icon icon={shown().icon} class={shown().ink} />}</If>
      <Text class="min-w-0 flex-1 select-text text-sm text-muted-foreground">{props.message}</Text>
      {props.children}
    </View>
  );
}
