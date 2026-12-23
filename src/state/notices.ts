import { signal } from "nsh";
import { type Route, route } from "./router";

/** Something that was done, told at the foot of the window, with the one thing to do about it: undo it, show it. */
export interface Notice {
  message: string;
  action?: { label: string; onPress: () => void };
}

const shown = signal<{ notice: Notice; page: string } | null>(null);
/** The page itself, not where on it the person is, such as a tab. */
const pageOf = (now: Route): string =>
  now.page === "simulation" ? now.simulationId : now.page === "space" ? now.spaceId : now.page;

/** The notice to show now. One belongs to the page it was given on, and goes with it. */
export const notice = (): Notice | null => {
  const now = shown();
  return now !== null && now.page === pageOf(route()) ? now.notice : null;
};
/** Shows `next` in the place of the last one, until it is dismissed or acted on or the page changes. No timer takes it away. */
export const showNotice = (next: Notice): void => shown.set({ notice: next, page: pageOf(route()) });
export const dismissNotice = (): void => shown.set(null);
