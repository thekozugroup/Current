import { View } from "nsh";
import type { SimulationSummary } from "../api/types";
import { route, selectedSimulation } from "../state/router";
import { EmptyState, RoundTicks, statusNames } from "../ui";

function runState({ status, progress }: SimulationSummary): string {
  if (status === "draft") return "This simulation has not been run yet.";
  return `${statusNames[status]}, round ${progress.round} of ${progress.totalRounds}.`;
}

/** Where a simulation's run stands, on both tabs. The results and the graph take this page's place. */
export function SimulationPage() {
  const tab = () => {
    const now = route();
    return now.page === "simulation" ? now.tab : "overview";
  };
  return (
    <View role="tabpanel" class="flex-1">
      <If
        when={selectedSimulation() !== null}
        else={<EmptyState title="This simulation no longer exists" message="Pick another one in the sidebar." />}
      >
        <EmptyState
          title={tab() === "overview" ? "Overview" : "Simulation"}
          message={selectedSimulation() ? runState(selectedSimulation()!) : ""}
        >
          <If when={selectedSimulation() !== null && selectedSimulation()!.status !== "draft"}>
            <RoundTicks size="page" progress={selectedSimulation()!.progress} />
          </If>
        </EmptyState>
      </If>
    </View>
  );
}
