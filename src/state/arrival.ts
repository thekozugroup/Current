import { computed } from "nsh";

/**
 * What somebody asked for with a control that goes away as it is shown: the control had the focus, so what takes its
 * place takes the focus too. The sidebar, which stays, does not ask.
 */
type Asked = "page" | "person" | "posts";

/** `left` once the change of page it was made for is over. */
let asked: { what: Asked; id: string; left?: boolean } | null = null;

/** Says what is about to be shown of a simulation, or that the page of a space is. */
export function askFor(what: Asked, id: string): void {
  asked = { what, id };
}

/** Whether this was asked for. Says so once. */
export function wasAsked(what: Asked, id: string): boolean {
  if (asked?.what !== what || asked.id !== id) return false;
  asked = null;
  return true;
}

/**
 * Takes what was asked for just before a change of page, and gives the function that puts it back for that change, which
 * may be put off or refused. What an earlier change left is dropped, so that no later one takes the focus for it.
 */
export function holdAsked(): () => void {
  const held = asked?.left ? null : asked;
  asked = null;
  return () => {
    asked = held;
    // A press can change the page twice, to a simulation and then to its tab, before any page has read this.
    if (held) setTimeout(() => (held.left = true), 0);
  };
}

/**
 * How often the page of a simulation or a space was asked for so far. `here` names it while its page is on screen, and is
 * read on each visit: the form and the results lead to one another without a new page.
 */
export const createArrivals = (here: () => string | null): (() => number) =>
  computed<number>((before = 0) => {
    const id = here();
    return id !== null && wasAsked("page", id) ? before + 1 : before;
  });
