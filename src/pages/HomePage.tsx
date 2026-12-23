import { Image, Text, View } from "nsh";
import appIcon from "../../assets/icon/hicolor/128x128.png";
import { isEmpty, libraryState, loadSample, refreshLibrary } from "../state/library";
import { addEndpoint, providers } from "../state/providers";
import { openNewSimulation, openSimulation } from "../state/router";
import { Button, EmptyState } from "../ui";

async function openSample(): Promise<void> {
  const sample = await loadSample();
  if (sample) openSimulation(sample.simulationId);
}

/** The way in for someone who has never opened the app. */
function FirstRun() {
  const connected = () => providers().length > 0;
  return (
    <View class="flex-1 items-center justify-center p-8">
      <View class="max-w-[420px] items-center gap-5 pb-11">
        <Image src={appIcon} accessibilityLabel="Current's icon" class="size-16" />
        <Text role="header" class="text-center text-lg font-semibold text-foreground">
          Ask a simulated population what it would do, and see how opinions move as people talk.
        </Text>
        <View class="flex-row gap-2">
          <If
            when={connected()}
            else={<Button size="large" label="Add endpoint" look="primary" onPress={() => addEndpoint()} />}
          >
            <Button size="large" label="New simulation" look="primary" onPress={() => openNewSimulation()} />
          </If>
          <Button size="large" label="Load sample space" onPress={() => void openSample()} />
        </View>
        <Text class="text-center text-xs text-subtle-foreground">
          {connected()
            ? "The sample was written by hand and needs no key."
            : "An endpoint is the model that plays the people.\nThe sample was written by hand and needs no key."}
        </Text>
      </View>
    </View>
  );
}

/** What the app opens with: how to start on a first run, else what to do next. */
export function HomePage() {
  return (
    <>
      <If when={isEmpty()}>
        <FirstRun />
      </If>
      <If when={libraryState() === "failed"}>
        <EmptyState title="Your spaces could not be read" message="Reload them. If it happens again, restart Current.">
          <Button label="Reload spaces" look="primary" onPress={() => void refreshLibrary()} />
        </EmptyState>
      </If>
      <If when={libraryState() === "ready" && !isEmpty()}>
        <EmptyState title="Select a simulation, or create one" message="Your simulations are in the sidebar.">
          <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
        </EmptyState>
      </If>
    </>
  );
}
