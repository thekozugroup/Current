import { batch, effect, keymap, openUrl, platform, signal } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import type { SimulationSummary } from "../api/types";
import { METRICS_GUIDE, REPORT_A_PROBLEM } from "../pages/settings/links";
import { canCompare, openComparison } from "../pages/space/comparing";
import { openForm } from "../state/open-form";
import { sidebarVisible } from "../state/preferences";
import { currentSimulation, openNewSimulation, openSettings, route, setTab } from "../state/router";
import { canExport, canRun, canStop, duplicateAndOpen, exportNames, exportSimulation } from "../state/simulation-actions";
import { shortcuts } from "../state/shortcuts";
import { askForNewSpace, askToDeleteSimulation, askToRun, askToStop } from "./dialogs";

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

/** A command of the menu bar. `run` is `null` while there is nothing it could do. */
interface Command {
  label: string;
  shortcut?: string;
  run: () => (() => void) | null;
  /** Leaves the shortcut to a text field that has the keyboard focus. */
  when?: "always" | "notEditing";
}

const always = (act: () => void) => () => act;
/** An action on the simulation on screen, for the statuses it applies to. */
const onSimulation =
  (applies: (simulation: SimulationSummary) => boolean, act: (simulation: SimulationSummary) => void) =>
  () => {
    const simulation = currentSimulation();
    return simulation && applies(simulation) ? () => act(simulation) : null;
  };

const commands = {
  settings: { label: "Settings…", shortcut: shortcuts.settings, run: always(() => openSettings()) },
  newSimulation: { label: "New Simulation", shortcut: shortcuts.newSimulation, run: always(() => openNewSimulation()) },
  newSpace: { label: "New Space…", shortcut: shortcuts.newSpace, run: always(askForNewSpace) },
  save: { label: "Save Draft", shortcut: shortcuts.save, run: () => openForm()?.save ?? null },
  exportReport: {
    label: exportNames.markdown,
    shortcut: shortcuts.export,
    run: onSimulation(canExport, ({ id }) => void exportSimulation(id, "markdown")),
  },
  exportData: { label: exportNames.json, run: onSimulation(canExport, ({ id }) => void exportSimulation(id, "json")) },
  search: { label: "Search…", shortcut: shortcuts.search, run: always(openSearch) },
  toggleSidebar: { label: "Toggle Sidebar", shortcut: shortcuts.toggleSidebar, run: always(toggleSidebar) },
  overview: {
    label: "Overview",
    shortcut: shortcuts.overview,
    run: () => (route().page === "simulation" ? () => setTab("overview") : null),
  },
  simulation: {
    label: "Simulation",
    shortcut: shortcuts.simulation,
    run: () => (route().page === "simulation" ? () => setTab("simulation") : null),
  },
  run: {
    label: "Run",
    shortcut: shortcuts.run,
    // A form on screen may hold changes that are not saved, so its own Run goes first.
    run: () => openForm()?.run ?? onSimulation(({ status }) => canRun(status), askToRun)(),
  },
  stop: {
    label: "Stop…",
    shortcut: shortcuts.stop,
    run: onSimulation(canStop, askToStop),
  },
  compare: {
    label: "Compare…",
    run: onSimulation((one) => one.status === "completed" && canCompare(one), ({ id }) => openComparison(id)),
  },
  duplicate: {
    label: "Duplicate",
    shortcut: shortcuts.duplicate,
    run: onSimulation(() => true, ({ id }) => void duplicateAndOpen(id)),
  },
  delete: {
    label: "Delete…",
    shortcut: shortcuts.delete,
    when: "notEditing",
    run: onSimulation(() => true, askToDeleteSimulation),
  },
} satisfies Record<string, Command>;

const item = (command: Command, label = command.label): MenuItem => ({
  label,
  shortcut: command.shortcut,
  when: command.when,
  disabled: command.run() === null,
  onSelect: () => command.run()?.(),
});

/** Items only macOS has. */
const onMac = (...items: MenuItem[]): MenuItem[] => (platform.os === "macos" ? items : []);

/** The application menu as it is now. Reactive: which items can be chosen follows the page. */
const applicationMenu = (): MenuItem[] => [
  {
    label: "Current",
    submenu: [
      { label: "About Current", onSelect: () => openSettings("about") },
      { type: "separator" },
      item(commands.settings),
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
      item(commands.newSimulation),
      item(commands.newSpace),
      { type: "separator" },
      item(commands.save),
      {
        label: "Export",
        disabled: commands.exportReport.run() === null,
        submenu: [item(commands.exportReport), item(commands.exportData)],
      },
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
      item(commands.search),
    ],
  },
  {
    label: "View",
    submenu: [
      item(commands.toggleSidebar, sidebarVisible.get() ? "Hide Sidebar" : "Show Sidebar"),
      { type: "separator" },
      item(commands.overview),
      item(commands.simulation),
      { type: "separator" },
      { role: "toggleFullScreen" },
    ],
  },
  {
    label: "Simulation",
    submenu: [
      item(commands.run),
      item(commands.stop),
      { type: "separator" },
      item(commands.compare),
      { type: "separator" },
      item(commands.duplicate),
      item(commands.delete),
    ],
  },
  { label: "Window", submenu: [{ role: "minimize" }, { role: "zoom" }] },
  {
    label: "Help",
    submenu: [
      { label: "How the Numbers Are Calculated", onSelect: () => void openUrl(METRICS_GUIDE) },
      { label: "Report a Problem", onSelect: () => void openUrl(REPORT_A_PROBLEM) },
    ],
  },
];

/**
 * Binds the shortcuts and sets the application menu. macOS shows the menu in its menu bar. Windows and
 * Linux show none while the app draws its title bar, so the bindings carry the shortcuts there and every
 * command has a control in the window. The menu is only sent when it changed: the lists it depends on are read again
 * every few seconds during a run.
 */
export function installCommands(): void {
  for (const command of Object.values<Command>(commands)) {
    if (command.shortcut) keymap.bind(command.shortcut, () => command.run()?.(), { when: command.when });
  }
  let sent = "";
  effect(() => {
    const menu = applicationMenu();
    // An entry finds out what to do as it is chosen, so what can be seen of it is all that can become out of date.
    const seen = JSON.stringify(menu);
    if (seen === sent) return;
    sent = seen;
    Menu.setApplicationMenu(menu);
  });
}
