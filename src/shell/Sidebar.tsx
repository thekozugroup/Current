import { platform, Text, View } from "nsh";
import { Plus, Search, Settings } from "nsh-icon-lucide";
import { staysInWindow } from "../state/arrival";
import { noSpaces } from "../state/library";
import { openNewSimulation, openSettings, route } from "../state/router";
import { shortcuts } from "../state/shortcuts";
import { controlHeight, IconButton, Row, SectionHeader, TooltipEdge } from "../ui";
import { openSearch } from "./commands";
import { askForNewSpace } from "./dialogs";
import { SpacesTree } from "./SpacesTree";
import { TitleBarRow, WindowActions } from "./TitleBarRow";

/** macOS draws its sidebar material behind the window, Windows 11 its own. Linux has none. */
const surface = platform.os === "macos" ? "" : platform.os === "windows" ? "bg-sidebar/70" : "bg-sidebar";

/** The navigation: the first commands, every space with its simulations, and the settings. */
export function Sidebar() {
  const isNew = () => {
    const now = route();
    return now.page === "new-simulation" && !now.simulationId;
  };
  return (
    <TooltipEdge.Provider value="start">
      <View {...staysInWindow()} role="navigation" accessibilityLabel="Sidebar" class={`flex-1 ${surface}`}>
        <TitleBarRow>
          <WindowActions inSidebar />
        </TitleBarRow>
        <View class="gap-0.5 px-2 pb-4">
          <Row
            icon={Plus}
            label="New simulation"
            testID="sidebar-new-simulation"
            shortcut={shortcuts.newSimulation}
            selected={isNew()}
            onPress={() => openNewSimulation()}
          />
          <Row icon={Search} label="Search" shortcut={shortcuts.search} onPress={openSearch} />
        </View>
        <View class="pb-1 pl-4 pr-2.5">
          <SectionHeader title="Spaces">
            <IconButton size="row" icon={Plus} label="New space" shortcut={shortcuts.newSpace} onPress={askForNewSpace} />
          </SectionHeader>
        </View>
        <View class="flex-1">
          <If when={noSpaces()} else={<SpacesTree />}>
            <Text class="px-4 pt-1 text-sm text-subtle-foreground">No spaces yet</Text>
          </If>
        </View>
        <View class="justify-center border-t border-sidebar-border px-2" style={{ height: controlHeight() + 16 }}>
          <Row
            icon={Settings}
            label="Settings"
            shortcut={shortcuts.settings}
            selected={route().page === "settings"}
            onPress={() => openSettings()}
          />
        </View>
      </View>
    </TooltipEdge.Provider>
  );
}
