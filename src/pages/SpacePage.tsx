import { Text, View } from "nsh";
import { simulationsIn } from "../state/library";
import { openNewSimulation, selectedSpace } from "../state/router";
import { Button, EmptyState, PageScroll } from "../ui";
import { readingWidth } from "../viz/styles";
import { Compare } from "./space/Compare";
import { SimulationTable } from "./space/SimulationTable";

/** A space: its simulations with their results, and any two of them compared. */
export function SpacePage() {
  const space = () => selectedSpace();
  const simulations = () => simulationsIn(space()?.id ?? "");
  const completed = () => simulations().filter((simulation) => simulation.status === "completed");
  return (
    <If
      when={simulations().length > 0}
      else={
        <EmptyState title="No simulations yet" message="Create one to see its results here.">
          <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
        </EmptyState>
      }
    >
      <PageScroll testID="space-page">
        <View class="@container w-full max-w-[1040px] gap-8 px-6 pb-12 pt-5">
          <If when={space()?.description}>
            {(description) => (
              <Text class={`${readingWidth} select-text text-sm leading-5 text-muted-foreground`}>{description()}</Text>
            )}
          </If>
          <SimulationTable simulations={simulations()} />
          <If when={completed().length > 1}>
            <Compare completed={completed()} />
          </If>
        </View>
      </PageScroll>
    </If>
  );
}
