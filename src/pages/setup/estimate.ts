import { batch, effect, signal } from "nsh";
import { request } from "../../api/client";
import type { Estimate } from "../../api/types";
import { createNewest } from "../../state/answers";
import type { Draft } from "./draft";
import { errorsFrom } from "./form";
import type { Problems } from "./problems";

/** How long the form rests after a change before the estimate is asked for again, in milliseconds. */
const DELAY = 400;

/** What a run of the form would take. It follows every change, and brings the problems on screen up to date. */
export function createEstimate(draft: Draft, problems: Problems) {
  const estimate = signal<Estimate | null>(null);
  /** The core could not work the last estimate out, though no input is wrong. */
  const failed = signal(false);
  const newest = createNewest();
  effect(() => {
    const config = draft.config();
    const id = draft.id();
    newest.drop();
    const ask = (): Promise<void> =>
      newest(
        () => request("simulations/estimate", { id, config }),
        (next) =>
          batch(() => {
            estimate.set(next);
            failed.set(false);
            problems.refresh(errorsFrom(next.problems, config));
          }),
        ({ fields }) => {
          const wrong = errorsFrom(fields, config);
          batch(() => {
            estimate.set(null);
            failed.set(Object.keys(wrong).length === 0);
            problems.showLive(wrong);
          });
        },
      );
    const wait = setTimeout(() => void ask(), DELAY);
    return () => clearTimeout(wait);
  });
  return { now: (): Estimate | null => estimate(), failed: (): boolean => failed() };
}
