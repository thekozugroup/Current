import { cleanup, effect, signal, type Accessor } from "nsh";

/** How long something has to stay the same before it counts as resting, in milliseconds. */
const REST = 120;

/**
 * What `now` was when it last stood still. While it changes many times a second, as under a drag, the old value stays,
 * so what takes long to work out is worked out once at the end. With `firstAtOnce` a change after a rest counts at once, so
 * that a single one is not late. Belongs to the component that calls it.
 */
export function createResting<T extends object>(now: Accessor<T>, { firstAtOnce = false } = {}): Accessor<T> {
  const rested = signal<T | null>(null);
  let timer: number | undefined;
  let started = false;
  effect(() => {
    const next = now();
    if (firstAtOnce && !started) {
      // What it starts with is no change.
      started = true;
      return;
    }
    const changing = timer !== undefined;
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      rested.set(next);
    }, REST);
    if (firstAtOnce && !changing) queueMicrotask(() => rested.set(next));
  });
  cleanup(() => clearTimeout(timer));
  return () => rested() ?? now();
}
