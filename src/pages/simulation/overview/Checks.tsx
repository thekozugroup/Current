import { Text, View } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { captionText } from "../../../ui";
import { DataTable, TableLine } from "../../../viz/DataTable";
import { counted } from "../../../viz/format";
import { checksOf, limitOfMethod, sampleUnchecked } from "../dashboard/readings";
import { Detail } from "./Detail";
import { Doubt } from "./Responses";

/** What was found, as a number of warnings and never as a verdict. */
function finding({ status }: Simulation, { reliability }: Results): string {
  const { length } = reliability.warnings;
  const found = length === 0 ? "No warnings" : counted(length, "warning", "warnings");
  return status === "running" ? `${found} so far. The rest is checked when the run finishes.` : `${found}.`;
}

/** What was checked about a run, and what each check found. */
export function Checks(props: { results: Results; simulation: Simulation }) {
  return (
    <Detail>
      <View class="gap-4">
        <View class="gap-1">
          <Text class="text-sm font-medium text-foreground">
            {props.simulation.sample ? sampleUnchecked : finding(props.simulation, props.results)}
          </Text>
          <Text class="text-sm text-foreground">{`${limitOfMethod}.`}</Text>
        </View>
        <If when={!props.simulation.sample}>
          <If when={props.results.reliability.warnings.length > 0}>
            <View class="gap-2">
              <Each of={props.results.reliability.warnings} key={(warning) => `${warning.kind}-${warning.outcomeId}`}>
                {(warning) => <Doubt warning={warning()} />}
              </Each>
            </View>
          </If>
          <DataTable label="What was checked">
            <Each of={checksOf(props.results)} key={(check) => check.name}>
              {(check) => (
                <TableLine>
                  <View class="min-w-0 flex-1 gap-0.5">
                    <Text class="text-sm text-foreground">{check().name}</Text>
                    <Text class={`${captionText} text-muted-foreground`}>{check().why}</Text>
                  </View>
                  <Text class="text-sm font-medium tabular-nums text-foreground">{check().value}</Text>
                </TableLine>
              )}
            </Each>
          </DataTable>
        </If>
        <Text class="select-text text-sm leading-5 text-muted-foreground">{props.results.reliability.caveat}</Text>
      </View>
    </Detail>
  );
}
