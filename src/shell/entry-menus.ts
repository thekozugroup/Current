import type { SimulationSummary, Space } from "../api/types";
import { duplicateSimulation } from "../state/library";
import { openNewSimulation, openSimulation } from "../state/router";
import type { MenuEntry } from "../ui";
import { askToDeleteSimulation, askToDeleteSpace, askToRenameSimulation, askToRenameSpace } from "./dialogs";

// Menus use title case, as the platform guidelines ask. Everything else in the window is in sentence case.

/** What can be done with a space: its row's menu, its right-click menu and its page's menu. */
export const spaceMenu = (space: Space): MenuEntry[] => [
  { label: "New Simulation", onSelect: () => openNewSimulation(space.id) },
  { label: "Rename…", onSelect: () => askToRenameSpace(space) },
  "separator",
  { label: "Delete…", destructive: true, onSelect: () => askToDeleteSpace(space) },
];

/** What can be done with a simulation, in the same three places. */
export const simulationMenu = (simulation: SimulationSummary): MenuEntry[] => [
  { label: "Rename…", onSelect: () => askToRenameSimulation(simulation) },
  {
    label: "Duplicate",
    onSelect: () =>
      void duplicateSimulation(simulation.id).then((copy) => {
        if (copy) openSimulation(copy.id);
      }),
  },
  "separator",
  { label: "Delete…", destructive: true, onSelect: () => askToDeleteSimulation(simulation) },
];
