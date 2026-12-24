import type { ViewRef } from "nsh";

/** How long something that was put on the page takes until it has its place and its height. */
const LAID_OUT = 50;

/** Brings something that was only now put on the page into view, once it has its place there. */
export function revealSoon(view: () => ViewRef | null): void {
  setTimeout(() => view()?.reveal({ vertical: "nearest" }), LAID_OUT);
}
