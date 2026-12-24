/** Testing an endpoint, from its row in the settings, its sheet and the setup form. */
import { batch, signal } from "nsh";
import type { ErrorReason, ProviderProbe, ProviderTestResult } from "../api/types";
import { createNewest } from "../state/answers";
import { testEndpoint } from "../state/providers";
import { decimal, type NoticeTone, whole } from "../ui";

/** What a request to an endpoint came to, to show in a `Notice`. */
export interface EndpointResult {
  tone: NoticeTone;
  message: string;
  /** The endpoint's own words about a failure. */
  remoteText?: string | null;
  /** What exactly went wrong, where that asks for a change to the endpoint. */
  reason?: ErrorReason | null;
}

/**
 * What a test without a model says about the key, by whether the endpoint checked it. `null` means that there is none.
 * An unchecked key leaves the endpoint untested, so it says what settles that.
 */
function keyMessage(keyChecked: boolean | null, next: string): EndpointResult {
  if (keyChecked === null) return { tone: "success", message: `The endpoint replied without a key. ${next}.` };
  return keyChecked
    ? { tone: "success", message: `The endpoint accepted the key. ${next}.` }
    : { tone: "warning", message: `The endpoint replied, but did not check the key. ${next}, then test again.` };
}

/** The outcome of a connection test. `next` is what to do after one without a model, without a full stop. */
export function testMessage(
  { ok, latencyMs, model, keyChecked, error, errorReason, remoteText }: ProviderTestResult,
  next: string,
): EndpointResult {
  if (!ok) return { tone: "danger", message: error ?? "The endpoint did not reply.", remoteText, reason: errorReason };
  if (!model) return keyMessage(keyChecked ?? null, next);
  const time = latencyMs < 1000 ? `${whole(latencyMs)} ms` : `${decimal(latencyMs / 1000, 1)} s`;
  return { tone: "success", message: `${model} replied in ${time}.` };
}

/** What in an endpoint's setup its failure asks to change. */
type Remedy = "key" | "timeout";
const REMEDIES: Partial<Record<ErrorReason, Remedy>> = { key_rejected: "key", timeout: "timeout" };

/**
 * The core says what went wrong in one sentence, and then sends the person to Settings to put it right. Where that can
 * be done in place, `steps` say what to do instead.
 */
export function fromHere({ message, reason }: Pick<EndpointResult, "message" | "reason">, steps: Record<Remedy, string>): string {
  const remedy = reason ? REMEDIES[reason] : undefined;
  if (!remedy) return message;
  const [whatHappened] = message.split(/\.(?: |$)/);
  return `${whatHappened}. ${steps[remedy]}.`;
}

/** The steps that begin with the endpoint's “Edit…” button. `choose` says how to get to it. */
const editSteps = (choose: string): Record<Remedy, string> => ({
  key: `${choose} to check the key`,
  timeout: `${choose} to raise the timeout or pick a faster model`,
});
/** The same where that button stands beside the endpoint. */
export const besideEdit = (failure: Pick<EndpointResult, "message" | "reason">): string => fromHere(failure, editSteps("Choose Edit…"));
/** The same elsewhere in the setup form, where that button may be out of view. */
export const aboveModel = (failure: Pick<EndpointResult, "message" | "reason">): string =>
  fromHere(failure, editSteps("Under Model, choose Edit…"));

/** A Test button and what came of it. `next` is what to do after a test without a model, as `testMessage` takes it. */
export function createEndpointTest(next: string) {
  const running = signal(false);
  const result = signal<EndpointResult | null>(null);
  const newest = createNewest();
  const settle = (outcome: EndpointResult | null): void =>
    batch(() => {
      running.set(false);
      result.set(outcome && { ...outcome, message: besideEdit(outcome) });
    });
  return {
    running: (): boolean => running(),
    result: (): EndpointResult | null => result(),
    run: (probe: ProviderProbe): Promise<void> => {
      result.set(null);
      running.set(true);
      return newest(
        () => testEndpoint(probe),
        (answer) => settle(testMessage(answer, next)),
        ({ message, remoteText, reason }) => settle({ tone: "danger", message, remoteText, reason }),
      );
    },
    /** Drops what was said, and what is still to come, about the endpoint as it was before a change. */
    forget: (): void => {
      newest.drop();
      settle(null);
    },
  };
}
