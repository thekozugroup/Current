import { View } from "nsh";
import { captionText } from "../../../ui";
import { Cut } from "../../../viz/Cut";
import { StanceMark } from "../../../viz/marks";

/** What someone said on a widget, with who and what it is about. */
export function QuoteLines(props: { text: string; by: string; stance: number | null; detail: string; lines: number; grow?: boolean }) {
  return (
    <View class={`gap-1 ${props.grow ? "flex-1 justify-between" : ""}`}>
      <Cut class="text-sm leading-5 text-foreground" lines={props.lines}>{`\u201c${props.text}\u201d`}</Cut>
      <View class="flex-row items-center gap-1.5">
        <StanceMark stance={props.stance} />
        <Cut class={`${captionText} min-w-0 flex-1 tabular-nums text-muted-foreground`}>{`${props.by}, ${props.detail}`}</Cut>
      </View>
    </View>
  );
}

