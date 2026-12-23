import { Text, View, type JSX } from "nsh";
import { captionText } from "../../../ui";
import type { Quote } from "../../../api/types";
import { roundName } from "../../../viz/format";
import { StanceMark } from "../../../viz/marks";
import { readingWidth } from "../../../viz/styles";

/** What a widget opens to, under the name of the widget. `note` says in one line what to know before reading it. */
export function Detail(props: { note?: string; action?: JSX.Element; children: JSX.Element }) {
  return (
    <View class="gap-3">
      <If when={!!props.note || !!props.action}>
        <View class="flex-row items-center justify-between gap-4">
          <Text class={`${captionText} min-w-0 flex-1 text-muted-foreground`}>{props.note ?? ""}</Text>
          {props.action}
        </View>
      </If>
      {props.children}
    </View>
  );
}

/** What was found, as lines of text. */
export function Lines(props: { lines: string[] }) {
  return (
    <View class="gap-1">
      <Each of={props.lines}>
        {(line) => <Text class="select-text text-sm leading-5 tabular-nums text-foreground">{line()}</Text>}
      </Each>
    </View>
  );
}

/** One question or theme: what it is at the left, what came of it at the right, one above the other when narrow. */
export function Entry(props: { title: string; detail?: string; first: boolean; aside?: JSX.Element; children: JSX.Element }) {
  return (
    <View class={`gap-x-10 gap-y-3 py-5 @[760px]:flex-row ${props.first ? "pt-1" : "border-t border-border"}`}>
      <View class="gap-1 @[760px]:w-[300px]">
        <Text class="text-sm font-semibold text-foreground">{props.title}</Text>
        <If when={!!props.detail}>
          <Text class="text-sm leading-5 text-muted-foreground">{props.detail!}</Text>
        </If>
        {props.aside}
      </View>
      <View class="min-w-0 gap-3 @[760px]:flex-1">{props.children}</View>
    </View>
  );
}

/** Something a person said, with who and when. */
export function QuoteText(props: { quote: Quote }) {
  const when = () => (props.quote.round === null ? "" : `, ${roundName(props.quote.round)}`);
  return (
    <View class="gap-1">
      <Text class="select-text text-sm leading-5 text-foreground">{`\u201c${props.quote.text}\u201d`}</Text>
      <View class="flex-row items-center gap-1.5">
        <StanceMark stance={props.quote.stance} />
        <Text class="text-xs text-subtle-foreground">{`${props.quote.agentName}${when()}`}</Text>
      </View>
    </View>
  );
}

/** Why a part of the page has nothing to show. */
export function Absent(props: { children: JSX.Element }) {
  return <Text class={`${readingWidth} text-sm leading-5 text-muted-foreground`}>{props.children}</Text>;
}

