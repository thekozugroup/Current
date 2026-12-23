import { Text, View, type JSX } from "nsh";
import { CircleAlert, CircleCheck, TriangleAlert } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { RemoteText } from "./remote-text";

export type NoticeTone = "plain" | "success" | "warning" | "danger";

const marks: Record<Exclude<NoticeTone, "plain">, { icon: string; ink: string; says: string }> = {
  success: { icon: CircleCheck, ink: "text-success", says: "Done" },
  warning: { icon: TriangleAlert, ink: "text-warning", says: "Warning" },
  danger: { icon: CircleAlert, ink: "text-destructive", says: "Problem" },
};

/** One thing to know, on a line of its own with a mark for what kind of thing it is. */
export function Notice(props: {
  tone: NoticeTone;
  message: string;
  /** What an endpoint said about it, in its own words. */
  remoteText?: string | null;
  children?: JSX.Element;
  live?: boolean;
  /** Centres one line of text on the button beside it. */
  center?: boolean;
}) {
  const mark = () => (props.tone === "plain" ? null : marks[props.tone]);
  return (
    <View accessibilityLiveRegion={props.live ? "polite" : "none"} class={`flex-row gap-2 self-stretch ${props.center ? "items-center" : "items-start"}`}>
      <If when={mark()}>{(shown) => <Icon icon={shown().icon} class={shown().ink} label={shown().says} />}</If>
      <View class="min-w-0 flex-1 gap-1">
        <Text class="select-text text-sm text-muted-foreground">{props.message}</Text>
        <RemoteText text={props.remoteText} />
      </View>
      {props.children}
    </View>
  );
}
