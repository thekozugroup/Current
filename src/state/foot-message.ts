import { signal } from "nsh";
import { type Route, route } from "./router";

/** Something that was done, told at the foot of the window, with the one thing to do about it: undo it, show it. */
export interface FootMessage {
  message: string;
  action?: { label: string; onPress: () => void };
  /**
   * Puts the keyboard focus on what the message is about, and says whether that is on screen. Called as the message goes
   * with the focus in it.
   */
  focusAfter?: () => boolean;
}

const shown = signal<{ message: FootMessage; page: string } | null>(null);
/** The page itself, not where on it the person is, such as a tab. */
const pageOf = (now: Route): string =>
  now.page === "simulation" ? now.simulationId : now.page === "space" ? now.spaceId : now.page;

/** The message to show now. One belongs to the page it was given on, and goes with it. */
export const footMessage = (): FootMessage | null => {
  const now = shown();
  return now !== null && now.page === pageOf(route()) ? now.message : null;
};
/** Shows `next` in the place of the last one, until it is dismissed or acted on or the page changes. No timer takes it away. */
export const showFootMessage = (next: FootMessage): void => shown.set({ message: next, page: pageOf(route()) });
export const dismissFootMessage = (): void => shown.set(null);
