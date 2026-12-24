import { Text, View } from "nsh";
import { simulationsIn } from "../state/library";
import { openNewSimulation, selectedSpace } from "../state/router";
import { Button, EmptyState, PageScroll, readingWidth } from "../ui";
import { PagePart } from "./PagePart";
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

/** What is in a space: its simulations with their results, and any two of them compared. */
function InSpace(props: { spaceId: string }) {
  const simulations = () => simulationsIn(props.spaceId);
  const completed = () => comparable(props.spaceId);
  return (
    <PagePart>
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
            <SimulationTable spaceId={props.spaceId} simulations={simulations()} />
            <If when={completed().length > 1}>
              <Compare spaceId={props.spaceId} completed={completed()} />
            </If>
          </View>
        </PageScroll>
      </If>
    </PagePart>
  );
}

/** The space the sidebar's selection names. Each is a page of its own, which opens at its start. */
export function SpacePage() {
  const shown = () => {
    const space = selectedSpace();
    return space ? [space.id] : [];
  };
  return (
    <>
      <DescriptionDialog />
      <Each of={shown()} key={(id) => id}>
        {(id) => <InSpace spaceId={id()} />}
      </Each>
    </>
  );
}
