import { cleanup } from "nsh";

/**
 * Where the keyboard focus goes when what had it is gone with a change of page: to the page that is shown. What stays in the
 * window keeps the focus, as the sidebar does.
 */

/**
 * The part of the page that had the focus last, or was pressed since: macOS leaves the focus where it is on a press. Also while
 * a dialog has it. `null` when it was something that stays.
 */
let last: object | null = null;
/** Gives the page on screen the focus. */
let page: (() => void) | null = null;

function handlersFor(part: object | null) {
  const here = (): void => {
    last = part;
  };
  return { onFocusIn: here, onTouchStart: here };
}

/** For the page's own view: `take` gives it the focus. */
export function onPageFocus(take: () => void): void {
  page = take;
  cleanup(() => {
    if (page === take) page = null;
  });
}

/** Gives the page the focus once it is there. */
export const enterPage = (): void => void setTimeout(() => page?.(), 0);

/**
 * Handlers for a view around what goes with a change of page. If it had the focus last as it goes, the page takes it. None of
 * these is inside another.
 */
export function goesWithPage() {
  const own = {};
  cleanup(() => {
    if (last !== own) return;
    last = null;
    enterPage();
  });
  return handlersFor(own);
}

/** Handlers for a view that stays whatever the page is, or that sees to its focus itself. */
export const staysInWindow = handlersFor(null);

/** What the Overview opens on the other tab. It takes the focus there, in place of the page. */
type Asked = "person" | "posts";

/** `left` once the change of page it was made for is over. */
let asked: { what: Asked; id: string; left?: boolean } | null = null;

/** Says what is about to be shown of a simulation. */
export function askFor(what: Asked, id: string): void {
  asked = { what, id };
  last = null;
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
