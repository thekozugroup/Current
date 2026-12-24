import { fontScale } from "nsh";

/**
 * A length in points that holds text, at the size of text the person chose in the system's settings: 28 stays 28, and
 * is 37 with text at 130%. Text grows by itself, lengths do not. So every height, width or sum that has text in it goes
 * through this: in a `style`, in the size of a widget, and in the size of text drawn on a canvas. `Icon` does so
 * itself. Gaps, padding and lines stay as they are. Reactive: read it where it is used. It never goes under the length itself.
 */
export const grown = (points: number): number => Math.ceil(points * Math.max(1, fontScale()));

/** The size of the text of the app, `text-sm`, and of its captions, `text-xs`: what a width of either is worked out with. */
export const textSize = (): number => grown(13);
export const captionSize = (): number => grown(12);

/** The usual height of a control: a button, a field, a row of a menu. What stands beside one or leaves room for one uses it too. */
export const controlHeight = (): number => grown(28);
