import { cleanup } from "nsh";

/**
 * Where the keyboard focus goes when what had it is gone with a change of page: to the page that is shown. What stays in the
 * window keeps the focus, as the sidebar does.
 */

/** A part of the window, which stays whatever the page is or goes with it. */
interface Part {
  stays: boolean;
}
/** The part that has the focus. `null` while a dialog has it, or nothing. */
let focused: Part | null = null;
/**
 * The part that goes with the page and had the focus last, or was pressed since. Also while a dialog has it. `null` when it was
 * something that stays.
 */
let last: Part | null = null;
/** Gives the page on screen the focus, unless something on it has it by then. */
let page: ((taken: () => boolean) => void) | null = null;

function handlersFor(part: Part) {
  const own = part.stays ? null : part;
  cleanup(() => {
    const before = focused;
    if (focused === part) focused = null;
    // A press on another part that goes with the page may have left the focus in this one.
    if (own === null || (last !== own && before !== own)) return;
    last = null;
    // The press that changed the page may have moved the focus to what stays, which is told only after it.
    enterUnless(() => last !== null || (focused !== null && focused !== before));
  });
  return {
    onFocusIn: (): void => {
      focused = part;
      last = own;
    },
    onFocusOut: (): void => {
      if (focused === part) focused = null;
    },
    // A press need not move the focus. What goes by one on the page leads to the page, also from the sidebar, and what goes by
    // one in the sidebar leaves the focus there, if it has it.
    onTouchStart: (): void => {
      if (own !== null || focused === null || focused.stays) last = own;
    },
  };
}

/** Whether the focus is on the page, or was last. For what sees to it itself as a control goes and the page stays. */
export const isOnPage = (): boolean => last !== null;

/** For the page's own view: `take` gives it the focus. */
export function onPageFocus(take: (taken: () => boolean) => void): void {
  page = take;
  cleanup(() => {
    if (page === take) page = null;
  });
}

/** Gives the page the focus once it is there, unless `taken` by then. */
function enterUnless(taken: () => boolean): void {
  setTimeout(() => page?.(taken), 0);
}

/**
 * Gives the page the focus once it is there, wherever the focus is. What has taken it on the new page by itself keeps it, as
 * the first field of a form does.
 */
export function enterPage(): void {
  const left = last;
  enterUnless(() => last !== null && last !== left);
}

/**
 * Handlers for a view around what goes with a change of page. If it had the focus last as it goes, the page takes it. None of
 * these is inside another.
 */
export const goesWithPage = () => handlersFor({ stays: false });

/** Handlers for a view that stays whatever the page is, or that sees to its focus itself. None of these is inside another. */
export const staysInWindow = () => handlersFor({ stays: true });

/**
 * For a key pressed anywhere around the parts: what it does comes from where the focus is, not from what was pressed before. In no
 * part, the focus is in something that stays, such as the edge that resizes the sidebar. What binds a key says so itself, as
 * nothing else hears that key.
 */
export function goByFocus(): void {
  last = focused?.stays ? null : focused;
}

/** What the Overview opens on the other tab. It takes the focus there, in place of the page. */
type Asked = "person" | "posts";

/** `left` once the change of page it was made for is over. */
let asked: { what: Asked; id: string; left?: boolean } | null = null;

/** Says what is about to be shown of a simulation. */
export function askFor(what: Asked, id: string): void {
  asked = { what, id };
  last = null;
  focused = null;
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
