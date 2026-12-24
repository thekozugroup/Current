import { View, type JSX } from "nsh";
import { TitleBar } from "nsh/base";
import { titleBar } from "nsh/desktop";
import { PanelLeft, Plus } from "nsh-icon-lucide";
import { staysInWindow } from "../state/arrival";
import { sidebarVisible } from "../state/preferences";
import { openNewSimulation } from "../state/router";
import { controlHeight, IconButton } from "../ui";
import { shortcuts } from "../state/shortcuts";
import { toggleSidebar } from "./commands";
import { TITLE_BAR_HEIGHT } from "./window";
import { pageStop } from "./page-focus";

/**
 * The row's height. It stays the title bar's own at every text size macOS has here, as the traffic lights keep their
 * place: their centre and the icons' stay on one line.
 */
const rowHeight = () => Math.max(TITLE_BAR_HEIGHT, controlHeight() + 6);

/**
 * A pane's part of the title bar. `TitleBar` keeps clear of the window buttons where the pane is under
 * them, and drags the window. The padding of the app goes inside it.
 */
export function TitleBarRow(props: { children: JSX.Element; class?: string }) {
  return (
    <TitleBar class="self-stretch" style={{ height: rowHeight() }}>
      <View class={`flex-1 flex-row items-center ${props.class ?? ""}`}>{props.children}</View>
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
    <View {...(props.inSidebar ? {} : staysInWindow())} class="flex-row items-center gap-0.5" style={{ paddingLeft: titleBar().left > 0 ? 0 : 10 }}>
      <IconButton
        ref={pageStop("sidebar")}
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
