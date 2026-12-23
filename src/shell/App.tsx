import { effect, Text, untracked, View } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { X } from "nsh-icon-lucide";
import {
  dismissError,
  isReadError,
  libraryError,
  libraryState,
  refreshLibrary,
  simulations,
  watchLibrary,
} from "../state/library";
import {
  lastSimulation,
  preferencesReady,
  SIDEBAR_MAX_WIDTH,
  SIDEBAR_MIN_WIDTH,
  sidebarVisible,
  sidebarWidth,
} from "../state/preferences";
import { refreshProviders } from "../state/providers";
import { currentSimulation, openSimulation, route } from "../state/router";
import { EndpointSheet } from "../pages/settings/EndpointSheet";
import { Button, IconButton, RemoteText } from "../ui";
import { installCommands } from "./commands";
import { ContentPane } from "./ContentPane";
import { ShellDialogs } from "./dialogs";
import { SearchDialog } from "./SearchDialog";
import { Sidebar } from "./Sidebar";

/** What went wrong with the last change, over the foot of the window until it is dismissed or works. */
function ErrorNotice() {
  return (
    <If when={libraryError()}>
      {(error) => (
        <View class="absolute inset-x-0 bottom-4 items-center" style={{ pointerEvents: "box-none" }}>
          <View
            role="alert"
            class="max-w-[480px] flex-row items-center gap-3 rounded-(--radius-card) border border-border bg-popover py-2 pl-3 pr-2 shadow-lg"
          >
            <View class="shrink gap-1">
              <Text class="text-sm text-popover-foreground">{error().message}</Text>
              <RemoteText text={error().remoteText} />
            </View>
            <If when={isReadError()}>
              <Button label="Reload spaces" onPress={() => void refreshLibrary()} />
            </If>
            <IconButton icon={X} label="Dismiss" onPress={dismissError} />
          </View>
        </View>
      )}
    </If>
  );
}

/** Opens the simulation that was open last once the lists are in, and keeps track of the one that is. */
function resumeLastSimulation(): void {
  let resumed = false;
  effect(() => {
    if (!preferencesReady() || libraryState() !== "ready") return;
    const shown = currentSimulation()?.id;
    untracked(() => {
      const last = lastSimulation.get();
      const first = !resumed;
      resumed = true;
      queueMicrotask(() => {
        if (shown && shown !== last) lastSimulation.set(shown);
        const there = simulations().find((one) => one.id === last);
        if (first && there && route().page === "home") openSimulation(there.id);
      });
    });
  });
}

/** The window: the sidebar and the content pane, side by side, each up to the window's top edge. */
export function App() {
  installCommands();
  watchLibrary();
  void refreshProviders();
  resumeLastSimulation();
  return (
    <View class="flex-1">
      <If when={preferencesReady()}>
        <ResizablePanelGroup handleClass="bg-sidebar-border" handleAccessibilityLabel="Resize the sidebar">
          <ResizablePanel
            size={sidebarWidth.get()}
            minSize={SIDEBAR_MIN_WIDTH}
            maxSize={SIDEBAR_MAX_WIDTH}
            fixed
            visible={sidebarVisible.get()}
            onResize={({ size }) => sidebarWidth.set(size)}
          >
            <Sidebar />
          </ResizablePanel>
          <ResizablePanel minSize={480}>
            <ContentPane />
          </ResizablePanel>
        </ResizablePanelGroup>
      </If>
      <EndpointSheet />
      <ShellDialogs />
      <SearchDialog />
      <ErrorNotice />
    </View>
  );
}
