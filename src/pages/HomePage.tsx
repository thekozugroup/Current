import { Image, Text, View } from "nsh";
import appIcon from "../../assets/icon/hicolor/128x128.png";
import { ENDPOINT_IN_SHORT } from "../endpoints/words";
import { libraryState, noSpaces, refreshLibrary } from "../state/library";
import { addEndpoint, providers } from "../state/providers";
import { openNewSimulation, openSample } from "../state/router";
import { Button, captionText, EmptyState, type Focusable } from "../ui";
import { PagePart } from "./PagePart";

const SAMPLE_IS_FREE = "The sample needs no endpoint.";

/** The way in for someone who has never opened the app. */
function FirstRun() {
  const connected = () => providers().length > 0;
  let newSimulation: Focusable | undefined;
  /** What is in the place of the button that adds the first endpoint takes its focus. */
  const add = () => addEndpoint(() => setTimeout(() => newSimulation?.focus(), 0));
  return (
    <View class="flex-1 items-center justify-center p-8">
      <View class="max-w-[420px] items-center gap-5 pb-11">
        <Image src={appIcon} accessibilityLabel="Current’s icon" class="size-16" />
        <Text role="header" class="text-center text-lg font-semibold text-foreground">
          See how a group of simulated people would react to your question
        </Text>
        <View class="flex-row gap-2">
          <If
            when={connected()}
            else={<Button size="large" label="Add endpoint…" look="primary" onPress={add} />}
          >
            <Button ref={(button) => (newSimulation = button)} size="large" label="New simulation" look="primary" onPress={() => openNewSimulation()} />
          </If>
          <Button size="large" label="Load sample space" onPress={() => void openSample()} />
        </View>
        <Text class={`${captionText} text-center text-subtle-foreground`}>
          {connected() ? SAMPLE_IS_FREE : `${ENDPOINT_IN_SHORT}\n${SAMPLE_IS_FREE}`}
        </Text>
      </View>
    </View>
  );
}

/** What the app opens with: how to start on a first run, else what to do next. */
export function HomePage() {
  return (
    <>
      <If when={noSpaces()}>
        <PagePart>
          <FirstRun />
        </PagePart>
      </If>
      <If when={libraryState() === "failed"}>
        <PagePart>
          <EmptyState title="Your spaces could not be read" message="Reload them. If it happens again, restart Current.">
            <Button label="Reload spaces" look="primary" onPress={() => void refreshLibrary()} />
          </EmptyState>
        </PagePart>
      </If>
      <If when={libraryState() === "ready" && !noSpaces()}>
        <PagePart>
          <EmptyState title="No simulation selected" message="Select one in the sidebar, or create one.">
            <Button label="New simulation" look="primary" onPress={() => openNewSimulation()} />
          </EmptyState>
        </PagePart>
      </If>
    </>
  );
}
