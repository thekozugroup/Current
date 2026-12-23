import { batch, effect, keymap, platform, signal } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { sidebarVisible } from "../state/preferences";
import { navigate, openNewSimulation } from "../state/router";
import { askForNewSpace } from "./dialogs";

/** The shortcuts, as `keymap` writes them. One place, for the menus, the tooltips and the bindings. */
export const shortcuts = {
  newSimulation: "mod+n",
  search: "mod+k",
  toggleSidebar: "mod+\\",
  settings: "mod+,",
} as const;

const searching = signal(false);
export const searchOpen = (): boolean => searching();
/** What the search field holds. */
const searched = signal("");
export const searchText = (): string => searched();
export const setSearchText = (text: string): void => searched.set(text);
/** Opens the search with an empty field. */
export const openSearch = (): void =>
  batch(() => {
    searched.set("");
    searching.set(true);
  });
export const closeSearch = (): void => searching.set(false);

export const toggleSidebar = (): void => sidebarVisible.set(!sidebarVisible.get());
export const openSettings = (): void => navigate({ page: "settings" });

/** Items only macOS has. */
const onMac = (...items: MenuItem[]): MenuItem[] => (platform.os === "macos" ? items : []);

/**
 * Binds the shortcuts and sets the application menu. macOS shows the menu in its menu bar. Windows and
 * Linux show none while the app draws its title bar, so the bindings carry the shortcuts there and every
 * command has a control in the window.
 */
export function installCommands(): void {
  keymap.bind({
    [shortcuts.newSimulation]: () => openNewSimulation(),
    [shortcuts.search]: openSearch,
    [shortcuts.toggleSidebar]: toggleSidebar,
    [shortcuts.settings]: openSettings,
  });
  effect(() => {
    Menu.setApplicationMenu([
      {
        label: "Current",
        submenu: [
          { role: "about" },
          { type: "separator" },
          { label: "Settings…", shortcut: shortcuts.settings, onSelect: openSettings },
          { type: "separator" },
          { role: "hide" },
          ...onMac({ role: "hideOthers" }, { role: "showAll" }),
          { type: "separator" },
          { role: "quit" },
        ],
      },
      {
        label: "File",
        submenu: [
          { label: "New Simulation", shortcut: shortcuts.newSimulation, onSelect: () => openNewSimulation() },
          { label: "New Space…", onSelect: askForNewSpace },
          { type: "separator" },
          { role: "close" },
        ],
      },
      {
        label: "Edit",
        submenu: [
          { role: "undo" },
          { role: "redo" },
          { type: "separator" },
          { role: "cut" },
          { role: "copy" },
          { role: "paste" },
          { role: "selectAll" },
          { type: "separator" },
          { label: "Search…", shortcut: shortcuts.search, onSelect: openSearch },
        ],
      },
      {
        label: "View",
        submenu: [
          {
            label: sidebarVisible.get() ? "Hide Sidebar" : "Show Sidebar",
            shortcut: shortcuts.toggleSidebar,
            onSelect: toggleSidebar,
          },
          { type: "separator" },
          { role: "toggleFullScreen" },
        ],
      },
      { label: "Window", submenu: [{ role: "minimize" }, { role: "zoom" }] },
    ]);
  });
}
