import { platform } from "nsh";

/** The shortcuts, as `keymap` writes them. One place, for the menus, the tooltips and the bindings. */
export const shortcuts = {
  newSimulation: "mod+n",
  newSpace: "shift+mod+n",
  save: "mod+s",
  export: "mod+e",
  search: "mod+k",
  // The Mac's own shortcut for a sidebar. Its modifiers mean something else on other systems.
  toggleSidebar: platform.os === "macos" ? "ctrl+cmd+s" : "mod+\\",
  overview: "mod+1",
  simulation: "mod+2",
  run: "mod+r",
  stop: "mod+.",
  duplicate: "mod+d",
  delete: "mod+backspace",
  settings: "mod+,",
} as const;
