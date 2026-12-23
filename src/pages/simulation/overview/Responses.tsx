import { Text, View } from "nsh";
import { TriangleAlert } from "nsh-icon-lucide";
import type { Bands, Decision, FinalSource, Responses, Warning } from "../../../api/types";
import { captionText, Icon } from "../../../ui";
import { Cell, DataTable, HeadCell, TableLine, WideCell } from "../../../viz/DataTable";
import { Caution } from "../../../viz/LeftOut";
import { percent, whole } from "../../../viz/format";

/** What the counts of the last answers are called, after what the final numbers come from. */
const lastNames: Record<FinalSource, string> = { poll: "Final poll", lastRound: "Latest answers", baseline: "First answers" };

const columns: [string, "asked" | "clear" | "unclear" | "noReply"][] = [
  ["Asked", "asked"],
  ["Clear", "clear"],
  ["Unclear", "unclear"],
  ["No reply", "noReply"],
];

/** Who is behind a number and who is not, in the last answers and the first. Nothing for a run that did not count them. */
export function ResponseCounts(props: { last: Responses | null; first: Responses | null; source: FinalSource }) {
  const rows = () => {
    // Without a discussion the last answers are the first ones.
    const last = props.last && { name: lastNames[props.source], counts: props.last };
    const first = props.first && props.source !== "baseline" ? { name: "First answers", counts: props.first } : null;
    return [last, first].filter((row) => row !== null);
  };
  return (
    <If when={rows().length > 0}>
      <View class="max-w-[520px]" testID="response-counts">
        <DataTable label="How many people are behind this">
          <TableLine head>
            <HeadCell class="flex-1">People</HeadCell>
            <Each of={columns} key={([name]) => name}>
              {(column) => <HeadCell class="w-[64px]" align="right">{column()[0]}</HeadCell>}
            </Each>
          </TableLine>
          <Each of={rows()} key={(row) => row.name}>
            {(row) => (
              <TableLine>
                <WideCell class="min-w-0 flex-1">
                  <Text class="text-sm text-foreground">{row().name}</Text>
                  <If when={row().counts.inDoubt}>
                    <View role="image" accessibilityLabel={`${row().name}: in doubt`}>
                      <Icon icon={TriangleAlert} size={14} class="text-warning" />
                    </View>
                  </If>
                </WideCell>
                <Each of={columns} key={([name]) => name}>
                  {(column) => <Cell class="w-[64px]" align="right">{whole(row().counts[column()[1]])}</Cell>}
                </Each>
              </TableLine>
            )}
          </Each>
        </DataTable>
        <If when={rows().some(({ counts }) => counts.inDoubt)}>
          <View class="pt-2">
            <Caution lines={2}>Marked where enough people are missing to change what the numbers say</Caution>
          </View>
        </If>
      </View>
    </If>
  );
}

/** What the word in the table means. `as` is what an answer could not be read as. */
export function UnclearMeaning(props: { as: string }) {
  return (
    <Text class={`${captionText} max-w-[640px] select-text text-muted-foreground`}>
      {`Unclear means that the person answered, but not in a form that could be read as ${props.as}, even after being asked a second time. Only clear answers are in the numbers.`}
    </Text>
  );
}

/** Why a number is not a clear result: the engine's words, and what the number is of everyone who was asked. */
export function Doubt(props: { warning: Warning | undefined; ofEveryone?: string | null }) {
  return (
    <If when={props.warning}>
      {(warning) => (
        <View class="flex-row gap-2.5" testID="doubt">
          <View class="pt-0.5">
            <Icon icon={TriangleAlert} size={14} class="text-warning" />
          </View>
          <Text class="max-w-[640px] flex-1 select-text text-sm leading-5 text-foreground">
            {[warning().message, props.ofEveryone].filter(Boolean).join(" ")}
          </Text>
        </View>
      )}
    </If>
  );
}

const share = (count: number, asked: number): string => `${percent(count / asked)}, ${whole(count)} of ${whole(asked)}`;

/** Support as a part of everyone who was asked, which is the least it can be. */
export const supportOfEveryone = ({ support }: Bands, { asked }: Responses): string | null =>
  asked === 0 || support.total === 0 ? null : `Of everyone asked, ${share(support.count, asked)}, are known to support the statement.`;

/** The same for the option most people chose. */
export function topOfEveryone(decision: Decision): string | null {
  if (decision.kind !== "choice" || !decision.responses || decision.responses.asked === 0) return null;
  const top = decision.options.find(({ option }) => option === decision.top);
  return top?.latest ? `Of everyone asked, ${share(top.latest.count, decision.responses.asked)}, are known to have chosen \u201c${top.option}\u201d.` : null;
}
