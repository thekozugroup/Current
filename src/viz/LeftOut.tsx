import { context, View } from "nsh";
import { TriangleAlert } from "nsh-icon-lucide";
import type { Responses } from "../api/types";
import { captionText, Cut, grown, Icon, safeWidth, whole } from "../ui";
import { leftOut, leftOutOf, leftOutText } from "./format";
import { BandMark } from "./marks";

/** Whether each number has its own mark of caution. They are `plain` on a page that has said not to use any. */
export const CautionMarks = context<"marked" | "plain">("marked");

/** A line with the mark that says to be careful with a number. */
export function Caution(props: { children: string; lines?: number }) {
  return (
    <View testID="caution" class="flex-row items-start gap-1.5">
      <View class="pt-px">
        <Icon icon={TriangleAlert} size={13} class="text-warning" />
      </View>
      <Cut class={`${captionText} min-w-0 flex-1 tabular-nums text-foreground`} lines={props.lines}>{props.children}</Cut>
    </View>
  );
}

/** Whether a question has people who are in none of its shares. Runs from before they were counted do not say. */
export const hasLeftOut = (responses: Responses | null | undefined): responses is Responses => !!responses && leftOut(responses) > 0;

/** The same for `If`: the people of a question that somebody is missing from, or nothing. */
export const ifLeftOut = (responses: Responses | null | undefined): Responses | null => (hasLeftOut(responses) ? responses : null);

export type LeftOutForm = "count" | "parts";

function lineText(responses: Responses, form: LeftOutForm): string {
  if (form === "count") return responses.inDoubt ? leftOutOf(responses) : `${whole(leftOut(responses))} left out`;
  return responses.inDoubt ? `${leftOutOf(responses)}: ${leftOutText(responses)}` : leftOutText(responses);
}

/** How wide the line gets at most, with its mark. */
export const leftOutWidth = (responses: Responses, form: LeftOutForm): number => (responses.inDoubt ? 21 : 16) + Math.ceil(safeWidth(lineText(responses, form), grown(12)));

/**
 * The people who are missing from a number, on one line under it: "4 left out" where there is little room, "3 unclear,
 * 1 no reply" elsewhere. Where the core says that they could change what the number says, the line is a caution. Draws
 * nothing when nobody is missing.
 */
export function LeftOutLine(props: { responses: Responses | null | undefined; form: LeftOutForm }) {
  return (
    <If when={ifLeftOut(props.responses)}>
      {(responses) => (
        <If
          when={responses().inDoubt && CautionMarks() === "marked"}
          else={
            <View class="flex-row items-center gap-1.5">
              <BandMark band="unclear" size={8} />
              <Cut class={`${captionText} min-w-0 flex-1 tabular-nums text-muted-foreground`}>{lineText(responses(), props.form)}</Cut>
            </View>
          }
        >
          <Caution>{lineText(responses(), props.form)}</Caution>
        </If>
      )}
    </If>
  );
}
