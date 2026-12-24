import { createArrivals } from "../state/arrival";
import { route } from "../state/router";
import { ArrivalView } from "./ArrivalView";
import { SetupForm } from "./setup/SetupForm";

/** The setup form on a page of its own: for a new simulation, or for the one the route names. */
export function NewSimulationPage() {
  const at = () => {
    const now = route();
    return now.page === "new-simulation" ? now : null;
  };
  const arrivals = createArrivals(() => at()?.simulationId ?? null);
  return (
    <ArrivalView arrivals={arrivals()} label="Setup">
      <SetupForm simulationId={at()?.simulationId ?? null} spaceId={at()?.spaceId ?? null} />
    </ArrivalView>
  );
}
