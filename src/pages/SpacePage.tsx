import { Text, View } from "nsh";
import { createArrivals } from "../state/arrival";
import { simulationsIn } from "../state/library";
import { openNewSimulation, route, selectedSpace } from "../state/router";
import { Button, EmptyState, PageScroll, readingWidth } from "../ui";
import { ArrivalView } from "./ArrivalView";
import { Compare } from "./space/Compare";
import { comparable } from "./space/comparing";
import { DescriptionDialog } from "./space/DescriptionDialog";
import { SimulationTable } from "./space/SimulationTable";

/** What the space is about, in the words of whoever made it. */
function Description() {
  return (
    <If when={selectedSpace()?.description}>
      {(description) => (
        <Text testID="space-about" class={`${readingWidth} select-text text-sm leading-5 text-muted-foreground`}>{description()}</Text>
      )}
    </If>
  );
}

/** A space: its simulations with their results, and any two of them compared. */
export function SpacePage() {
  const space = () => selectedSpace();
  const simulations = () => simulationsIn(space()?.id ?? "");
  const completed = () => comparable(space()?.id ?? "");
  const arrivals = createArrivals(() => {
    const here = route();
    return here.page === "space" ? here.spaceId : null;
  });
  return (
    <ArrivalView arrivals={arrivals()} label={space()?.name ?? "Space"}>
      <DescriptionDialog />
      <If
        when={simulations().length > 0}
        else={
          <>
            <View class="px-6 pt-5"><Description /></View>
            <EmptyState title="No simulations yet" message="Create one to see its results here.">
              <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
            </EmptyState>
          </>
        }
      >
        <PageScroll testID="space-page">
          <View class="w-full max-w-[1040px] gap-8 px-6 pb-12 pt-5">
            <Description />
            <SimulationTable spaceId={space()?.id ?? ""} simulations={simulations()} />
            <If when={completed().length > 1}>
              <Compare spaceId={space()?.id ?? ""} completed={completed()} />
            </If>
          </View>
        </PageScroll>
      </If>
    </ArrivalView>
  );
}
