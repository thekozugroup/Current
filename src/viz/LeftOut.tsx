import { context, View } from "nsh";
import { TriangleAlert } from "nsh-icon-lucide";
import type { Responses } from "../api/types";
import { captionSize, captionText, Cut, grown, Icon, whole } from "../ui";
import { leftOut, leftOutOf, leftOutText } from "./format";
import { BandMark } from "./marks";
import { figureWidth } from "./share-rows";

/** Whether each number has its own mark of caution. They are `plain` on a page that has said not to use any. */
export const CautionMarks = context<"marked" | "plain">("marked");

/** What the mark of caution says to those who do not see it. */
export const beCareful = "Be careful";

/** The size of that mark, and the space after it. */
const MARK = 13;
const MARK_GAP = 6;

/** A line with the mark that says to be careful with a number. `atEnd` puts both against the right edge. */
export function Caution(props: { children: string; lines?: number; atEnd?: boolean }) {
  return (
    <View testID="caution" class={`flex-row items-start ${props.atEnd ? "justify-end" : ""}`} style={{ gap: MARK_GAP }}>
      <View class="pt-px">
        <Icon icon={TriangleAlert} size={MARK} class="text-warning" label={beCareful} />
      </View>
      <Cut class={`${captionText} min-w-0 ${props.atEnd ? "shrink" : "flex-1"} tabular-nums text-foreground`} lines={props.lines}>{props.children}</Cut>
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

/** How wide the line gets at most, with the mark of a caution. */
export const leftOutWidth = (responses: Responses, form: LeftOutForm): number => (responses.inDoubt ? grown(MARK) + MARK_GAP : 0) + Math.ceil(figureWidth(lineText(responses, form), captionSize()));

/**
 * The people who are missing from a number, on one line under it: "4 left out" where there is little room, "3 unclear,
 * 1 no reply" elsewhere. Where the core says that they could change what the number says, the line is a caution. Draws
 * nothing when nobody is missing. As a `legend` of a bar or a chart of views it has the mark of who is unclear;
 * `atEnd` puts it against the right edge.
 */
export function LeftOutLine(props: { responses: Responses | null | undefined; form: LeftOutForm; legend?: boolean; atEnd?: boolean }) {
  return (
    <If when={ifLeftOut(props.responses)}>
      {(responses) => (
        <If
          when={responses().inDoubt && CautionMarks() === "marked"}
          else={
            <View class="flex-row items-center gap-1.5">
              <If when={props.legend && CautionMarks() === "marked"}><BandMark band="unclear" size={8} /></If>
              <Cut class={`${captionText} min-w-0 flex-1 tabular-nums text-muted-foreground ${props.atEnd ? "text-right" : ""}`}>{lineText(responses(), props.form)}</Cut>
            </View>
          }
        >
          <Caution atEnd={props.atEnd}>{lineText(responses(), props.form)}</Caution>
        </If>
      )}
    </If>
  );
}
