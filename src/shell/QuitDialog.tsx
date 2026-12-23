import { simulations } from "../state/library";
import { answerQuit, quitQuestion } from "../state/quitting";
import { counted, Dialog } from "../ui";

/** Asks before the app quits while a simulation of its own is running, and says when one does not stop in time. */
export function QuitDialog() {
  const step = () => quitQuestion()?.step;
  const count = (): number => quitQuestion()?.runs.length ?? 0;
  /** The runs it is about: "“Prices” is", "2 simulations are". */
  const runs = (): string => {
    const name = count() === 1 ? simulations().find(({ id }) => id === quitQuestion()?.runs[0])?.name : undefined;
    return name === undefined ? counted(count(), "simulation is", "simulations are") : `“${name}” is`;
  };
  return (
    <Dialog
      testID="quit"
      open={quitQuestion() !== null}
      onClose={() => void answerQuit("stay")}
      title={step() === "late" ? `${runs()} still stopping` : `${runs()} still running`}
      message={
        step() === "late"
          ? "Quitting now may lose the last answers."
          : `Quitting stops ${count() > 1 ? "them" : "it"}. What was collected is kept.`
      }
      cautious
      cancel={step() === "late" ? "Stay" : "Keep running"}
      action={step() === "late" ? "Quit anyway" : step() === "stopping" ? "Stopping…" : "Stop and quit"}
      actionDisabled={step() === "stopping"}
      onAction={() => void answerQuit("go")}
    />
  );
}
