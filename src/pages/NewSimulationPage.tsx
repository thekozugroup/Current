import { View } from "nsh";
import { askForNewSpace } from "../shell/dialogs";
import { spaces } from "../state/library";
import { navigate, selectedSpace } from "../state/router";
import { Button, EmptyState, Select } from "../ui";

/** The start of a new simulation: the space it goes in. */
export function NewSimulationPage() {
  return (
    <If
      when={spaces().length > 0}
      else={
        <EmptyState title="Create a space first" message="A space keeps related simulations together, like a project.">
          <Button label="Create space" look="primary" onPress={askForNewSpace} />
        </EmptyState>
      }
    >
      <View class="w-[688px] max-w-full px-6 py-4">
        <Select
          label="Space"
          placeholder="Choose a space"
          options={spaces().map((space) => ({ value: space.id, label: space.name }))}
          value={selectedSpace()?.id ?? null}
          onChange={(spaceId) => navigate({ page: "new-simulation", spaceId })}
        />
      </View>
    </If>
  );
}
