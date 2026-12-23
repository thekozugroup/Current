import { View } from "nsh";
import { openSettings } from "../shell/commands";
import { isEmpty, libraryState, loadSample, refreshLibrary } from "../state/library";
import { openNewSimulation, openSimulation } from "../state/router";
import { Button, EmptyState } from "../ui";

async function openSample(): Promise<void> {
  const sample = await loadSample();
  if (sample) openSimulation(sample.simulationId);
}

/** What the app opens with: how to start on a first run, else what to do next. */
export function HomePage() {
  return (
    <>
      <If when={isEmpty()}>
        <EmptyState
          title="Add a provider to run a simulation"
          message="Current asks a population of simulated people your question, using a model you connect. To look around first, load the sample space. It needs no key."
        >
          <View class="flex-row gap-2">
            <Button label="Load sample space" onPress={() => void openSample()} />
            <Button label="Add provider" look="primary" onPress={openSettings} />
          </View>
        </EmptyState>
      </If>
      <If when={libraryState() === "failed"}>
        <EmptyState title="Your spaces could not be read" message="Reload them. If it happens again, restart Current.">
          <Button label="Reload spaces" look="primary" onPress={() => void refreshLibrary()} />
        </EmptyState>
      </If>
      <If when={libraryState() === "ready" && !isEmpty()}>
        <EmptyState title="Choose a simulation" message="Pick one in the sidebar to see its results, or set up a new one.">
          <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
        </EmptyState>
      </If>
    </>
  );
}
