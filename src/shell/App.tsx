import { Text, View } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";
import { X } from "nsh-icon-lucide";
import { dismissError, isReadError, libraryError, refreshLibrary, watchLibrary } from "../state/library";
import {
  preferencesReady,
  SIDEBAR_MAX_WIDTH,
  SIDEBAR_MIN_WIDTH,
  sidebarVisible,
  sidebarWidth,
} from "../state/preferences";
import { Button, IconButton } from "../ui";
import { installCommands } from "./commands";
import { ContentPane } from "./ContentPane";
import { ShellDialogs } from "./dialogs";
import { SearchDialog } from "./SearchDialog";
import { Sidebar } from "./Sidebar";

/** What went wrong with the last change, over the foot of the window until it is dismissed or works. */
function ErrorNotice() {
  return (
    <If when={libraryError() !== null}>
      <View class="absolute inset-x-0 bottom-4 items-center" style={{ pointerEvents: "box-none" }}>
        <View
          role="alert"
          class="max-w-[480px] flex-row items-center gap-3 rounded-(--radius-card) border border-border bg-popover py-2 pl-3 pr-2 shadow-lg"
        >
          <Text class="shrink text-sm text-popover-foreground">{libraryError()!.message}</Text>
          <If when={isReadError()}>
            <Button label="Reload spaces" onPress={() => void refreshLibrary()} />
          </If>
          <IconButton icon={X} label="Dismiss" onPress={dismissError} />
        </View>
      </View>
    </If>
  );
}

/** The window: the sidebar and the content pane, side by side, each up to the window's top edge. */
export function App() {
  installCommands();
  watchLibrary();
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
      <ShellDialogs />
      <SearchDialog />
      <ErrorNotice />
    </View>
  );
}
