import type { SimulationSummary, Space } from "../api/types";
import { askToDescribeSpace } from "../pages/space/DescriptionDialog";
import { moveSimulation, spaces } from "../state/library";
import { openNewSimulation, openSetup, openSimulation } from "../state/router";
import { canRun, duplicateAndOpen } from "../state/simulation-actions";
import type { MenuEntry } from "../ui";
import { askForSpaceFor, askToDeleteSimulation, askToDeleteSpace, askToRenameSimulation, askToRenameSpace } from "./dialogs";
import { startRenaming } from "./renaming";

// Menus use title case, as the platform guidelines ask. Everything else in the window is in sentence case.

/** Where a menu is: `row` for the sidebar, whose names change in place, and `page` for a page's title. */
type Place = "row" | "page";

/** What can be done with a space: its row's menu, its right-click menu and its page's menu. */
export const spaceMenu = (space: Space, place: Place = "page"): MenuEntry[] => [
  { label: "New Simulation", onSelect: () => openNewSimulation(space.id) },
  ...(place === "row"
    ? ([{ label: "Rename", onSelect: () => startRenaming(space.id) }] satisfies MenuEntry[])
    : ([
        { label: "Rename…", onSelect: () => askToRenameSpace(space) },
        // Its page is where the description is read.
        { label: space.description ? "Edit Description…" : "Add Description…", onSelect: () => askToDescribeSpace(space) },
      ] satisfies MenuEntry[])),
  "separator",
  { label: "Delete…", destructive: true, onSelect: () => askToDeleteSpace(space) },
];

/** What can be done with a simulation, in the same three places. */
export function simulationMenu(simulation: SimulationSummary, place: Place = "page"): MenuEntry[] {
  const others = spaces().filter((space) => space.id !== simulation.spaceId);
  // A draft's page is its setup, so there it needs no item.
  const setup: MenuEntry[] =
    simulation.status === "draft"
      ? []
      : [
          {
            label: canRun(simulation.status) ? "Edit Setup" : "Show Setup",
            onSelect: () => openSetup(simulation.id),
          },
        ];
  return [
    ...(place === "row"
      ? ([
          { label: "Open", onSelect: () => openSimulation(simulation.id) },
          ...setup,
          "separator",
          { label: "Rename", onSelect: () => startRenaming(simulation.id) },
        ] satisfies MenuEntry[])
      : ([...setup, { label: "Rename…", onSelect: () => askToRenameSimulation(simulation) }] satisfies MenuEntry[])),
    { label: "Duplicate", onSelect: () => void duplicateAndOpen(simulation.id) },
    {
      label: "Move to Space",
      submenu: [
        ...others.map((space) => ({
          label: space.name,
          onSelect: () => void moveSimulation(simulation.id, space.id),
        })),
        ...(others.length > 0 ? (["separator"] as const) : []),
        { label: "New Space…", onSelect: () => askForSpaceFor(simulation) },
      ],
    },
    "separator",
    { label: "Delete…", destructive: true, onSelect: () => askToDeleteSimulation(simulation) },
  ];
}
