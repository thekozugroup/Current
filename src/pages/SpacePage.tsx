import { Text, View } from "nsh";
import { simulationsIn } from "../state/library";
import { openNewSimulation, selectedSpace } from "../state/router";
import { Button, EmptyState, PageScroll } from "../ui";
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
        <EmptyState title="No simulations in this space" message="Set one up and its results are kept here.">
          <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
        </EmptyState>
      }
    >
      <PageScroll testID="space-page">
        <View class="@container w-full max-w-[1040px] gap-8 px-6 pb-12 pt-5">
          <If when={!!space()?.description}>
            <Text class="max-w-[640px] select-text text-sm leading-5 text-muted-foreground">
              {space()!.description}
            </Text>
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
