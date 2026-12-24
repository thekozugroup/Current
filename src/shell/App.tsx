import { effect, untracked, View } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { goByFocus } from "../state/arrival";
import { runNews, watchFinishedRuns } from "../state/finished-runs";
import { libraryState, simulations, watchLibrary } from "../state/library";
import {
  lastSimulation,
  preferencesReady,
  SIDEBAR_MAX_WIDTH,
  SIDEBAR_MIN_WIDTH,
  sidebarVisible,
  sidebarWidth,
} from "../state/preferences";
import { refreshProviders } from "../state/providers";
import { watchQuitting } from "../state/quitting";
import { currentSimulation, openSimulation, route } from "../state/router";
import { EndpointSheet } from "../pages/settings/EndpointSheet";
import { Spoken } from "../ui";
import { installCommands } from "./commands";
import { ContentPane } from "./ContentPane";
import { ShellDialogs } from "./dialogs";
import { Foot } from "./Foot";
import { QuitDialog } from "./QuitDialog";
import { SearchDialog } from "./SearchDialog";
import { Sidebar } from "./Sidebar";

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
  watchFinishedRuns();
  watchQuitting();
  void refreshProviders();
  resumeLastSimulation();
  return (
    <View class="flex-1">
      <If when={preferencesReady()}>
        <View class="flex-1" onKeyDown={goByFocus}>
          <ResizablePanelGroup
            handleClass="bg-sidebar-border group-hover:bg-mark group-active:bg-mark group-focus-visible:w-[3px] group-focus-visible:bg-ring"
            handleAccessibilityLabel="Resize the sidebar"
          >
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
        </View>
      </If>
      <EndpointSheet />
      <ShellDialogs />
      <SearchDialog />
      <QuitDialog />
      <Foot />
      <Spoken text={runNews()} />
    </View>
  );
}
