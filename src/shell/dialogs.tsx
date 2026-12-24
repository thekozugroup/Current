import { computed, signal } from "nsh";
import { request } from "../api/client";
import { isGoing } from "../api/status";
import type { SimulationSummary, Space } from "../api/types";
import { holdsResults } from "../pages/setup/draft";
import {
  createSpace,
  deleteSimulation,
  deleteSpace,
  moveSimulation,
  renameSimulation,
  renameSpace,
  simulationsIn,
} from "../state/library";
import { currentSimulation, navigate, openSpace, selectedSpace } from "../state/router";
import { RUNNING_AGAIN_DELETES, runSimulation, stopSimulation } from "../state/simulation-actions";
import { counted, Dialog, Input } from "../ui";
import { RunCost } from "./RunCost";

type Naming =
  | { kind: "create-space" }
  | { kind: "move-to-new-space"; simulation: SimulationSummary }
  | { kind: "rename-space"; space: Space }
  | { kind: "rename-simulation"; simulation: SimulationSummary };
type Removal = { kind: "space"; space: Space } | { kind: "simulation"; simulation: SimulationSummary };

const rerun = signal<SimulationSummary | null>(null);
const stopping = signal<string | null>(null);
const naming = signal<Naming | null>(null);
const removal = signal<Removal | null>(null);
const draft = signal("");

export function askForNewSpace(): void {
  draft.set("");
  naming.set({ kind: "create-space" });
}

/** Names a new space, and moves a simulation there. */
export function askForSpaceFor(simulation: SimulationSummary): void {
  draft.set("");
  naming.set({ kind: "move-to-new-space", simulation });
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

/** Runs a simulation. When an earlier run left results, asks first, as they are deleted. */
export async function askToRun(simulation: SimulationSummary): Promise<void> {
  // The lists do not say what a run used. Asking is the safe way when that cannot be read.
  const deletes =
    simulation.status !== "draft" && (await request("simulations/get", { id: simulation.id }).then(holdsResults, () => true));
  if (deletes) rerun.set(simulation);
  else await runSimulation(simulation.id);
}

/** Asks before a run is stopped, as it cannot go on afterwards. */
export function askToStop({ id }: Pick<SimulationSummary, "id">): void {
  stopping.set(id);
}

const namingCopy: Record<Naming["kind"], { title: string; message?: string; label: string; action: string }> = {
  "create-space": { title: "New space", message: "A space holds simulations that belong together.", label: "Space name", action: "Create space" },
  "move-to-new-space": { title: "Move to a new space", label: "Space name", action: "Create and move" },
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
  } else if (task.kind === "move-to-new-space") {
    const space = await createSpace(name);
    if (space) await moveSimulation(task.simulation.id, space.id);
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
    const onScreen = currentSimulation()?.id === task.simulation.id;
    if ((await deleteSimulation(task.simulation.id)) && onScreen) openSpace(task.simulation.spaceId);
  }
}

/** What goes, in the words of the question. */
function removalTitle(task: Removal | null): string {
  if (task === null) return "";
  if (task.kind === "simulation") return `Delete “${task.simulation.name}”?`;
  const count = simulationsIn(task.space.id).length;
  if (count === 0) return `Delete “${task.space.name}”?`;
  return `Delete “${task.space.name}” and its ${count === 1 ? "simulation" : counted(count, "simulation", "simulations")}?`;
}

function removalMessage(task: Removal | null): string {
  if (task?.kind === "simulation") {
    return isGoing(task.simulation)
      ? "The run stops, and its setup and results are deleted. This cannot be undone."
      : "Its setup and results are deleted. This cannot be undone.";
  }
  return task && simulationsIn(task.space.id).length > 0
    ? "Their setups and results are deleted too. This cannot be undone."
    : "The space is empty. This cannot be undone.";
}

/** The dialogs the sidebar, the menus and the page headers open. One of each for the window. */
export function ShellDialogs() {
  const copy = () => namingCopy[naming()?.kind ?? "create-space"];
  /** The simulation to run again, which stays while the dialog fades out. */
  let lastAsked: SimulationSummary | null = null;
  const asked = computed(() => (lastAsked = rerun() ?? lastAsked));
  return (
    <>
      <Dialog
        open={naming() !== null}
        onClose={() => naming.set(null)}
        title={copy().title}
        message={copy().message}
        action={copy().action}
        actionDisabled={!draft().trim()}
        hasField
        onAction={() => void finishNaming()}
      >
        <Input
          testID="name-field"
          label={copy().label}
          placeholder={naming()?.kind === "rename-simulation" ? undefined : "Membership"}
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
        title={removalTitle(removal())}
        message={removalMessage(removal())}
        action={removal()?.kind === "space" ? "Delete space" : "Delete simulation"}
        destructive
        onAction={() => void finishRemoval()}
      />
      <Dialog
        open={rerun() !== null}
        onClose={() => rerun.set(null)}
        title={`Run “${asked()?.name ?? ""}” again?`}
        message={RUNNING_AGAIN_DELETES}
        action="Delete and run"
        destructive
        onAction={() => {
          const simulation = rerun();
          rerun.set(null);
          if (simulation) void runSimulation(simulation.id);
        }}
      >
        <If when={asked()?.id}>{(id) => <RunCost simulationId={id()} />}</If>
      </Dialog>
      <Dialog
        testID="stop-run"
        open={stopping() !== null}
        onClose={() => stopping.set(null)}
        title="Stop this run?"
        message="It cannot be continued. What was collected is kept."
        cautious
        cancel="Keep running"
        action="Stop"
        onAction={() => {
          const id = stopping();
          stopping.set(null);
          if (id !== null) void stopSimulation(id);
        }}
      />
    </>
  );
}
