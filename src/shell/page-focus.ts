import { cleanup, type ViewRef } from "nsh";

/** The buttons of the title bar that can take the focus over, the first one that is there first. */
const stops: { menu: ViewRef | null; sidebar: ViewRef | null } = { menu: null, sidebar: null };

/** For the `ref` of one of these buttons, in the component that has it. */
export function pageStop(which: keyof typeof stops): (button: ViewRef) => void {
  let own: ViewRef | null = null;
  cleanup(() => {
    if (stops[which] === own) stops[which] = null;
  });
  return (button) => (stops[which] = own = button);
}

/** Puts the keyboard focus on the page's own menu, or beside it where the page has none, when what had the focus is gone. */
export const focusPage = (): void => (stops.menu ?? stops.sidebar)?.focus();

/**
 * For a control beside the page's menu that can go away as it is used, as Stop does once the run is over: the focus it has,
 * or gave to the question it asks, goes on to that menu then. Put `handlers` on a view around the control, and call
 * `used` as it is pressed.
 */
export function createHandover() {
  let focused = false;
  let asking = false;
  cleanup(() => {
    if (focused || asking) setTimeout(focusPage, 0);
  });
  return {
    handlers: {
      onFocusIn: () => {
        focused = true;
        asking = false;
      },
      onFocusOut: () => (focused = false),
    },
    used: () => (asking = focused),
  };
}
