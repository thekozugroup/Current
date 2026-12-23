import { signal } from "nsh";
import type { SimulationSummary, Space } from "../api/types";
import {
  createSpace,
  deleteSimulation,
  deleteSpace,
  renameSimulation,
  renameSpace,
  simulationsIn,
} from "../state/library";
import { navigate, openSpace, selectedSimulation, selectedSpace } from "../state/router";
import { Dialog, Input } from "../ui";

type Naming =
  | { kind: "create-space" }
  | { kind: "rename-space"; space: Space }
  | { kind: "rename-simulation"; simulation: SimulationSummary };
type Removal = { kind: "space"; space: Space } | { kind: "simulation"; simulation: SimulationSummary };

const naming = signal<Naming | null>(null);
const removal = signal<Removal | null>(null);
const draft = signal("");

export function askForNewSpace(): void {
  draft.set("");
  naming.set({ kind: "create-space" });
}

export function askToRenameSpace(space: Space): void {
  draft.set(space.name);
  naming.set({ kind: "rename-space", space });
}

export function askToRenameSimulation(simulation: SimulationSummary): void {
  draft.set(simulation.name);
  naming.set({ kind: "rename-simulation", simulation });
}

export function askToDeleteSpace(space: Space): void {
  removal.set({ kind: "space", space });
}

export function askToDeleteSimulation(simulation: SimulationSummary): void {
  removal.set({ kind: "simulation", simulation });
}

const namingCopy: Record<Naming["kind"], { title: string; label: string; action: string }> = {
  "create-space": { title: "New space", label: "Space name", action: "Create space" },
  "rename-space": { title: "Rename space", label: "Space name", action: "Rename space" },
  "rename-simulation": { title: "Rename simulation", label: "Simulation name", action: "Rename simulation" },
};

async function finishNaming(): Promise<void> {
  const task = naming();
  const name = draft().trim();
  if (!task || !name) return;
  naming.set(null);
  if (task.kind === "create-space") {
    const space = await createSpace(name);
    if (space) openSpace(space.id);
  } else if (task.kind === "rename-space") {
    await renameSpace(task.space.id, name);
  } else {
    await renameSimulation(task.simulation.id, name);
  }
}

async function finishRemoval(): Promise<void> {
  const task = removal();
  if (!task) return;
  removal.set(null);
  // Leave the page of what goes: a deleted simulation's space, or home for a deleted space.
  if (task.kind === "space") {
    const onScreen = selectedSpace()?.id === task.space.id;
    if ((await deleteSpace(task.space.id)) && onScreen) navigate({ page: "home" });
  } else {
    const onScreen = selectedSimulation()?.id === task.simulation.id;
    if ((await deleteSimulation(task.simulation.id)) && onScreen) openSpace(task.simulation.spaceId);
  }
}

function removalMessage(task: Removal): string {
  if (task.kind === "simulation") return "Its setup and results are deleted with it. This cannot be undone.";
  const count = simulationsIn(task.space.id).length;
  if (count === 0) return "The space is empty. This cannot be undone.";
  return count === 1
    ? "Its simulation is deleted with it. This cannot be undone."
    : `Its ${count} simulations are deleted with it. This cannot be undone.`;
}

/** The dialogs the sidebar, the menus and the page headers open. One of each for the window. */
export function ShellDialogs() {
  const copy = () => namingCopy[naming()?.kind ?? "create-space"];
  const removed = () => {
    const task = removal();
    if (!task) return "";
    return task.kind === "space" ? task.space.name : task.simulation.name;
  };
  return (
    <>
      <Dialog
        open={naming() !== null}
        onClose={() => naming.set(null)}
        title={copy().title}
        action={copy().action}
        actionDisabled={!draft().trim()}
        onAction={() => void finishNaming()}
      >
        <Input
          testID="name-field"
          label={copy().label}
          value={draft()}
          onChange={(value) => draft.set(value)}
          onSubmit={() => void finishNaming()}
          autoFocus
          selectOnFocus
        />
      </Dialog>
      <Dialog
        open={removal() !== null}
        onClose={() => removal.set(null)}
        title={`Delete “${removed()}”?`}
        message={removal() ? removalMessage(removal()!) : undefined}
        action={removal()?.kind === "space" ? "Delete space" : "Delete simulation"}
        destructive
        onAction={() => void finishRemoval()}
      />
    </>
  );
}
