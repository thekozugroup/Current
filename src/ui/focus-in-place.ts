import type { Focusable } from "./field";

/** The row at the place of one that is gone from a list, or the last one, or `undefined` when none is left. */
export const rowInPlace = <T,>(left: readonly T[], at: number): T | undefined => left[Math.min(at, left.length - 1)];

interface Gone {
  /** The keys of the rows that are left. */
  left: readonly (string | number)[];
  /** The place the row was at. */
  at: number;
  /** What takes the focus when no row is left. */
  otherwise?: Focusable;
  /** By when nothing else moves the focus any more, in milliseconds. */
  after?: number;
}

/** Gives the keyboard focus to what `rows` holds for the row in the place of the one that is gone. */
export function focusInPlace(rows: ReadonlyMap<string | number, Focusable>, { left, at, otherwise, after = 0 }: Gone): void {
  const next = rowInPlace(left, at);
  setTimeout(() => (next === undefined ? otherwise : rows.get(next))?.focus(), after);
}
