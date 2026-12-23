import { Text, View } from "nsh";
import type { Simulation } from "../../../api/types";
import { percent, RemoteText, whole } from "../../../ui";
import { Cell, DataTable, TableLine } from "../../../viz/DataTable";
import { duration } from "../../../viz/format";
import { Part } from "../../../viz/Part";
import { readingWidth } from "../../../viz/styles";
import { endpointOf, removedEndpoint, sampleModel } from "../words/run";

/** The model, the calls and the time. */
export function RunDetails(props: { simulation: Simulation; plannedCalls: number | null }) {
  const lines = (): [string, string][] => {
    const { config, model, usage, sample } = props.simulation;
    if (sample) return [["Model", sampleModel]];
    const { plannedCalls } = props;
    return [
      ["Endpoint", endpointOf(props.simulation) ?? removedEndpoint],
      ["Model", model || config.model || "Not set"],
      ["Temperature", config.temperature === null ? "The model\u2019s own" : String(config.temperature)],
      ["Model calls", whole(usage.calls)],
      ...(plannedCalls === null ? [] : [["Calls estimated before the run", whole(plannedCalls)] as [string, string]]),
      // A step is asked again before it counts as failed, so these are no part of the calls.
      ["Failed steps", `${whole(usage.failedCalls)}${usage.steps > 0 ? ` of ${whole(usage.steps)}, ${percent(usage.failedCalls / usage.steps)}` : ""}`],
      ["Tokens in", whole(usage.promptTokens)],
      ["Tokens out", whole(usage.completionTokens)],
      ["Time", duration(usage.durationMs)],
    ];
  };
  const failure = () => (props.simulation.status === "failed" ? props.simulation.error : null);
  return (
    <View class="gap-5">
      <If when={failure()}>
        {(reason) => (
          <Part title="Why it failed">
            <Text class={`${readingWidth} select-text text-sm leading-5 text-foreground`}>{reason()}</Text>
            <RemoteText text={props.simulation.remoteText} />
          </Part>
        )}
      </If>
      <DataTable label="Run details">
        <Each of={lines()} key={([name]) => name}>
          {(line) => (
            <TableLine>
              <Cell class="w-[240px]" muted>{line()[0]}</Cell>
              <Cell class="min-w-0 flex-1">{line()[1]}</Cell>
            </TableLine>
          )}
        </Each>
      </DataTable>
    </View>
  );
}
