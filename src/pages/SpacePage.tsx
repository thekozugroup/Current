import { Scroll, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { simulationsIn } from "../state/library";
import { openNewSimulation, openSimulation, selectedSpace } from "../state/router";
import { Button, EmptyState, RoundTicks, rowSurface, StatusDot, statusNames } from "../ui";

/** A space: its simulations, each with where its run stands. */
export function SpacePage() {
  const rows = () => simulationsIn(selectedSpace()?.id ?? "");
  return (
    <If
      when={rows().length > 0}
      else={
        <EmptyState title="No simulations in this space" message="Set one up and its results are kept here.">
          <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
        </EmptyState>
      }
    >
      <Scroll class="flex-1">
        <View class="max-w-[1040px] gap-0.5 px-4 py-2">
          <Each of={rows()} key={(simulation) => simulation.id}>
            {(simulation) => (
              <BaseButton
                onPress={() => openSimulation(simulation().id)}
                class={`h-9 flex-row items-center gap-2.5 px-2 ${rowSurface}`}
              >
                <StatusDot status={simulation().status} />
                <Text class="min-w-0 flex-1 text-sm text-foreground" style={{ numberOfLines: 1 }}>
                  {simulation().name}
                </Text>
                <If when={simulation().status === "running"}>
                  <RoundTicks progress={simulation().progress} />
                </If>
                <Text class="w-20 text-right text-sm text-muted-foreground">{statusNames[simulation().status]}</Text>
              </BaseButton>
            )}
          </Each>
        </View>
      </Scroll>
    </If>
  );
}
