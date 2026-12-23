import { answerQuit, quitQuestion, running } from "../state/quitting";
import { counted, Dialog } from "../ui";

/** Asks before the app quits while a simulation is running. */
export function QuitDialog() {
  const title = (): string => {
    const [first, ...others] = running();
    if (first === undefined) return "Quit Current?";
    return others.length === 0 ? `“${first.name}” is still running` : `${counted(others.length + 1, "simulation is", "simulations are")} still running`;
  };
  return (
    <Dialog
      open={quitQuestion() !== null}
      onClose={() => answerQuit("stay")}
      title={title()}
      message={`Quitting stops ${running().length > 1 ? "them" : "it"}. What was collected is kept.`}
      cautious
      cancel="Keep running"
      action="Stop and quit"
      onAction={() => answerQuit("go")}
    />
  );
}
