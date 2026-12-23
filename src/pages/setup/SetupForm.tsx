import { EmptyState } from "../../ui";

/** What the setup form edits. */
export type SetupFormProps = {
  /** The draft to edit, or `null` for a simulation that does not exist yet. */
  simulationId: string | null;
  /** The space a new simulation starts in, or `null` to let the person choose. */
  spaceId: string | null;
};

/**
 * The form that sets a simulation up: space, name, question, factors, people, outcomes, discussion,
 * model, and the bar with the estimate, Save draft and Run. The New simulation page shows it empty and
 * the simulation page shows it for a draft.
 */
export function SetupForm(props: SetupFormProps) {
  return (
    <EmptyState
      title={props.simulationId === null ? "New simulation" : "Draft"}
      message="The setup form is being built."
    />
  );
}
