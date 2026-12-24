import { cleanup, computed, effect, signal, untracked, View } from "nsh";
import type { SimulationSummary } from "../api/types";
import { libraryState, refreshLibrary } from "../state/library";
import { askFor, createArrivals } from "../state/arrival";
import { openForm } from "../state/open-form";
import { openSimulation, type Route, route, selectedSimulation } from "../state/router";
import { Button, Column, EmptyState, Notice } from "../ui";
import { ArrivalView } from "./ArrivalView";
import { SetupForm } from "./setup/SetupForm";
import { GraphTab } from "./simulation/graph/GraphTab";
import { Overview } from "./simulation/overview/Overview";
import { createRunStore } from "./simulation/run-store";

const tab = () => {
  const now = route();
  return now.page === "simulation" ? now.tab : "overview";
};

/** One simulation on two tabs, which share what is selected, or its setup before its first run. */
function OpenSimulation(props: { simulation: SimulationSummary }) {
  const run = createRunStore(props.simulation.id);
  // A visit to another page is for that one to take, also while this one is still here.
  const arrivals = createArrivals(() => {
    const here = route();
    return here.page === "simulation" && here.simulationId === props.simulation.id ? here.simulationId : null;
  });
  const draft = () => props.simulation.status === "draft";
  const unsaved = () => openForm()?.unsaved() ?? false;
  /** The form that was shown last and is not needed any more. */
  const closed = signal<{ on: Route } | null>(null);
  /**
   * The form, by the visit it was opened on, or `null` when the results are shown. A run that was started somewhere
   * else does not take unsaved changes away: the form stays until `closed` names it, or the person goes on.
   */
  const editing = computed<{ on: Route } | null>((before) => {
    const here = route();
    if (draft()) return { on: here };
    return before?.on === here && closed() !== before ? before : null;
  });
  let gone = false;
  cleanup(() => (gone = true));
  effect(() => {
    const form = editing();
    if (form === null || draft() || unsaved()) return;
    // Saving made it a draft again, or the changes were let go. The library knows which once it is read.
    void refreshLibrary().then(() => {
      if (!gone && untracked(() => !draft() && !unsaved())) closed.set(form);
    });
  });
  const unreadable = () => run.simulation() === null && run.error() !== null;
  return (
    <ArrivalView arrivals={arrivals()} label={props.simulation.name} role={editing() ? undefined : "tabpanel"}>
      <View role="header" accessibilityLabel={editing() ? "Setup" : tab() === "overview" ? "Overview" : "Simulation"} class="h-px" />
      <If
        when={editing()}
        else={
          <If
            when={unreadable()}
            else={
              <If when={tab() === "overview"} else={<GraphTab run={run} />}>
                <Overview run={run} />
              </If>
            }
          >
            <EmptyState title="This simulation could not be read" message={run.error()?.message ?? ""}>
              <Button label="Try again" onPress={run.reload} />
            </EmptyState>
          </If>
        }
      >
        <If when={!draft() && unsaved()}>
          <Column class="py-3" testID="ran-elsewhere">
            <Notice tone="warning" live center message="This was run somewhere else. Your changes are not saved.">
              {/* The form asks about its changes first, as on every way out of it. */}
              <Button
                label="Show results"
                onPress={() => {
                  askFor("page", props.simulation.id);
                  openSimulation(props.simulation.id);
                }}
              />
            </Notice>
          </Column>
        </If>
        <SetupForm simulationId={props.simulation.id} spaceId={props.simulation.spaceId} />
      </If>
    </ArrivalView>
  );
}

/** The simulation the sidebar's selection names. */
export function SimulationPage() {
  const shown = () => {
    const simulation = selectedSimulation();
    return simulation ? [simulation] : [];
  };
  return (
    <View class="flex-1">
      <Each of={shown()} key={(simulation) => simulation.id}>
        {(simulation) => <OpenSimulation simulation={simulation()} />}
      </Each>
      <If when={shown().length === 0 && libraryState() === "ready"}>
        <EmptyState title="This simulation no longer exists" message="Pick another one in the sidebar." />
      </If>
    </View>
  );
}
