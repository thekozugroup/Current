import { View, type JSX } from "nsh";
import { TitleBar } from "nsh/base";
import { titleBar } from "nsh/desktop";
import { PanelLeft, Plus } from "nsh-icon-lucide";
import { sidebarVisible } from "../state/preferences";
import { openNewSimulation } from "../state/router";
import { IconButton } from "../ui";
import { shortcuts, toggleSidebar } from "./commands";

/**
 * A pane's part of the title bar. `TitleBar` keeps clear of the window buttons where the pane is under
 * them, and drags the window. The padding of the app goes inside it.
 */
export function TitleBarRow(props: { children: JSX.Element; class?: string }) {
  return (
    <TitleBar class="h-11 self-stretch">
      <View class={`h-11 flex-1 flex-row items-center ${props.class ?? ""}`}>{props.children}</View>
    </TitleBar>
  );
}

/**
 * The sidebar toggle, and the plus while the sidebar and its "New simulation" row are hidden. With no window
 * buttons before them (Windows, Linux, full screen) the toggle's icon starts at the content inset of 16: 10
 * and the 6 inside its 28 point box.
 */
export function WindowActions(props: { inSidebar?: boolean }) {
  return (
    <View class="flex-row items-center gap-0.5" style={{ paddingLeft: titleBar().left > 0 ? 0 : 10 }}>
      <IconButton
        icon={PanelLeft}
        label={sidebarVisible.get() ? "Hide sidebar" : "Show sidebar"}
        shortcut={shortcuts.toggleSidebar}
        onPress={toggleSidebar}
      />
      <If when={!props.inSidebar}>
        <IconButton
          icon={Plus}
          label="New simulation"
          testID="titlebar-new-simulation"
          shortcut={shortcuts.newSimulation}
          onPress={() => openNewSimulation()}
        />
      </If>
    </View>
  );
}
