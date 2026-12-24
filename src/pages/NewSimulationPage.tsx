import { route } from "../state/router";
import { PagePart } from "./PagePart";
import { SetupForm } from "./setup/SetupForm";

/** The setup form on a page of its own: for a new simulation, or for the one the route names. */
export function NewSimulationPage() {
  const at = () => {
    const now = route();
    return now.page === "new-simulation" ? now : null;
  };
  return (
    <PagePart>
      <SetupForm simulationId={at()?.simulationId ?? null} spaceId={at()?.spaceId ?? null} />
    </PagePart>
  );
}
