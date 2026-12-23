import { View } from "nsh";
import { TriangleAlert } from "nsh-icon-lucide";
import type { Responses } from "../api/types";
import { captionText, Icon } from "../ui";
import { Cut } from "./Cut";
import { leftOut, leftOutOf, leftOutText, whole } from "./format";
import { BandMark } from "./marks";

/** A line with the mark that says to be careful with a number. */
export function Caution(props: { children: string; lines?: number }) {
  return (
    <View class="flex-row items-start gap-1.5">
      <View class="pt-px">
        <Icon icon={TriangleAlert} size={13} class="text-warning" />
      </View>
      <Cut class={`${captionText} min-w-0 flex-1 tabular-nums text-foreground`} lines={props.lines}>{props.children}</Cut>
    </View>
  );
}

/** Whether a question has people who are in none of its shares. Runs from before they were counted do not say. */
export const hasLeftOut = (responses: Responses | null | undefined): responses is Responses => !!responses && leftOut(responses) > 0;

/**
 * The people who are missing from a number, on one line under it: "4 left out" where there is little room, "3 unclear,
 * 1 no reply" elsewhere. Where the core says that they could change what the number says, the line is a caution. Draws
 * nothing when nobody is missing.
 */
export function LeftOutLine(props: { responses: Responses | null | undefined; form: "count" | "parts" }) {
  const text = () => {
    const responses = props.responses!;
    if (props.form === "count") return responses.inDoubt ? leftOutOf(responses) : `${whole(leftOut(responses))} left out`;
    return responses.inDoubt ? `${leftOutOf(responses)}: ${leftOutText(responses)}` : leftOutText(responses);
  };
  return (
    <If when={hasLeftOut(props.responses)}>
      <If
        when={props.responses!.inDoubt}
        else={
          <View class="flex-row items-center gap-1.5">
            <BandMark band="unclear" size={8} />
            <Cut class={`${captionText} min-w-0 flex-1 tabular-nums text-muted-foreground`}>{text()}</Cut>
          </View>
        }
      >
        <Caution>{text()}</Caution>
      </If>
    </If>
  );
}
