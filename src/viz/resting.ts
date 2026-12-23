import { cleanup, effect, signal, type Accessor } from "nsh";

/** How long something has to stay the same before it counts as resting, in milliseconds. */
const REST = 120;

/**
 * What `now` was when it last stood still. While it changes many times a second, as under a drag, the old value stays,
 * so what takes long to work out is worked out once at the end. Belongs to the component that calls it.
 */
export function createResting<T extends object>(now: Accessor<T>): Accessor<T> {
  const rested = signal<T | null>(null);
  let timer: number | undefined;
  effect(() => {
    const next = now();
    clearTimeout(timer);
    timer = setTimeout(() => rested.set(next), REST);
  });
  cleanup(() => clearTimeout(timer));
  return () => rested() ?? now();
}
