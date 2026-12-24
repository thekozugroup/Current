import { computed } from "nsh";
import { simulations } from "../state/library";
import { answerQuit, quitQuestion, type Question } from "../state/quitting";
import { counted, Dialog } from "../ui";

/** Which runs a sentence is about: "“Prices” is", "2 simulations are". */
function subject(ids: readonly string[]): string {
  const name = ids.length === 1 ? simulations().find(({ id }) => id === ids[0])?.name : undefined;
  return name === undefined ? counted(ids.length, "simulation is", "simulations are") : `“${name}” is`;
}

/** What is the case, and what quitting costs. */
function wordsOf({ runs, over, step }: Question): { title: string; message: string } {
  const going = runs.filter((id) => !over.includes(id));
  if (step === "late") return { title: `${subject(runs)} still stopping`, message: "Quitting now may lose the last answers." };
  if (over.length === 0) {
    return { title: `${subject(going)} still running`, message: `Quitting stops ${going.length > 1 ? "them" : "it"}. What was collected is kept.` };
  }
  if (going.length === 0) {
    return {
      title: `${subject(over)} not saved yet`,
      message: over.length > 1 ? "If you quit now, they count as failed. Their answers are kept." : "If you quit now, it counts as failed. Its answers are kept.",
    };
  }
  return {
    title: `${subject(going)} still running`,
    message: `Quitting stops ${going.length > 1 ? "them" : "it"} and keeps what was collected. ${subject(over)} over but not saved yet, and ${over.length > 1 ? "count" : "counts"} as failed if you quit.`,
  };
}

/** Asks before the app quits while a simulation of its own is not done, and says when one does not stop in time. */
export function QuitDialog() {
  /** The question on screen, which stays while the dialog fades out. */
  let last: Question | null = null;
  const question = computed(() => (last = quitQuestion() ?? last));
  const step = () => question()?.step;
  /** Whether a run is still to be stopped, not only an end to be saved. */
  const stops = () => step() !== "late" && question()?.over.length !== question()?.runs.length;
  const words = () => {
    const asked = question();
    return asked ? wordsOf(asked) : { title: "", message: "" };
  };
  return (
    <Dialog
      testID="quit"
      open={quitQuestion() !== null}
      onClose={() => void answerQuit("stay")}
      title={words().title}
      message={words().message}
      cautious
      cancel={stops() ? "Keep running" : "Stay"}
      action={step() === "stopping" ? (stops() ? "Stopping…" : "Quitting…") : stops() ? "Stop and quit" : "Quit anyway"}
      actionDisabled={step() === "stopping"}
      onAction={() => void answerQuit("go")}
    />
  );
}
