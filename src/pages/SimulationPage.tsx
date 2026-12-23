import { View } from "nsh";
import type { SimulationSummary } from "../api/types";
import { libraryState } from "../state/library";
import { route, selectedSimulation } from "../state/router";
import { Button, EmptyState } from "../ui";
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
  const draft = () => props.simulation.status === "draft";
  const unreadable = () => run.simulation() === null && run.error() !== null;
  return (
    <View role={draft() ? undefined : "tabpanel"} class="flex-1">
      <View role="header" accessibilityLabel={draft() ? "Setup" : tab() === "overview" ? "Overview" : "Simulation"} class="h-px" />
      <If
        when={draft()}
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
        <SetupForm simulationId={props.simulation.id} spaceId={props.simulation.spaceId} />
      </If>
    </View>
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
