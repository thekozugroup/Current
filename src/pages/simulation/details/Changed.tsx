import { Text, View } from "nsh";
import type { MindsChanged, Results } from "../../../api/types";
import { Button, percent, signed } from "../../../ui";
import { DataTable, TableLine } from "../../../viz/DataTable";
import { FlowTable } from "../../../viz/FlowTable";
import { bandNames, bandOf, intervalText, isEmpty, nobodyAnswered, ofTotal } from "../../../viz/format";
import { StanceMark } from "../../../viz/marks";
import { Part } from "../../../viz/Part";
import type { RunStore } from "../run-store";
import { furthest } from "../words/moves";
import { Absent, Detail, Lines } from "./Detail";

/** Who went from which view to which, and who went furthest. */
export function Changed(props: { results: Results; run: RunStore; missing: string; onShowPerson: (agentId: string) => void }) {
  props.run.needGraph();
  const minds = () => props.results.mindsChanged;
  /** What there is to count, which takes somebody with two clear views. */
  const counted = () => {
    const now = minds();
    return now && !isEmpty(now.changed) ? now : null;
  };
  const moved = () => furthest(props.run.graph());
  const lines = ({ changed, noise, detectable }: MindsChanged) => [
    `${ofTotal(changed)} people ended with another view: ${percent(changed.share)}, ${intervalText(changed)}.`,
    ...(noise ? [`${ofTotal(noise)} changed when asked twice with no discussion in between.`] : []),
    ...(detectable === false ? ["That share is no smaller, so the discussion may have changed nothing."] : []),
  ];
  return (
    <If when={counted()} else={<Absent>{minds() === null ? props.missing : `${nobodyAnswered}.`}</Absent>}>
      {(counts) => (
        <Detail>
          <View class="gap-6">
            <Lines lines={lines(counts())} />
            <FlowTable minds={counts()} />
            <If when={moved().length > 0}>
              <Part title="Who moved furthest">
                <DataTable label="Who moved furthest">
                  <Each of={moved()} key={(person) => person.id}>
                    {(person) => (
                      <TableLine>
                        <View class="min-w-0 flex-1 items-start">
                          <Button label={person().name} look="quiet" flush="start" onPress={() => props.onShowPerson(person().id)} />
                        </View>
                        <Stance value={person().from} />
                        <Text class="text-sm text-muted-foreground">to</Text>
                        <Stance value={person().to} />
                      </TableLine>
                    )}
                  </Each>
                </DataTable>
              </Part>
            </If>
          </View>
        </Detail>
      )}
    </If>
  );
}

function Stance(props: { value: number }) {
  return (
    <View class="w-[116px] flex-row items-center gap-1.5">
      <StanceMark stance={props.value} />
      <Text class="flex-1 text-sm text-muted-foreground">{bandNames[bandOf(props.value)]}</Text>
      <Text class="text-sm tabular-nums text-foreground">{signed(props.value)}</Text>
    </View>
  );
}
