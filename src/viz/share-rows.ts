/** How a list of shares is laid out: which form its rows take so that names can be read, and how many rows fit. */
import { textWidth } from "./Cut";

/**
 * The forms of a row, from the roomiest. `tall` has the name beside the value and the bar under both, `stacked` gives
 * the name a line of its own over the bar and the value, `low` puts all three on one line, `bare` leaves out the bar, and `wrapped`
 * is `bare` with a long name on two lines.
 */
export type RowForm = "tall" | "stacked" | "low" | "bare" | "wrapped";

export const rowHeights: Record<RowForm, number> = { tall: 27, stacked: 34, low: 16, bare: 16, wrapped: 32 };
export const ROW_GAP = 7;
/** The line that says how many are left. */
export const REST_LINE = 15;
export const BAR_WIDTH = 56;
export const ROW_SPACE = 10;
/** A mark before the name, with the space after it. */
export const MARK_WIDTH = 17;

const NAME_SIZE = 13;
const VALUE_SIZE = 12;

/** How wide figures are, which all take the width of a wide one. The estimate leaves room, as a cut number says nothing. */
export const figureWidth = (text: string, size: number): number => textWidth(text.replace(/1/g, "0"), size) * 1.08 + 3;

export interface RowText {
  name: string;
  value: string;
  marked?: boolean;
}

export interface RowPlan {
  forms: RowForm[];
  /** How many items have no row. */
  rest: number;
  valueWidth: number;
}

/** The height of rows with the space between them. */
const used = (forms: readonly RowForm[]): number =>
  forms.reduce((sum, form) => sum + rowHeights[form], 0) + Math.max(0, forms.length - 1) * ROW_GAP;
export const usedHeight = ({ forms, rest }: RowPlan): number => used(forms) + (rest > 0 ? ROW_GAP + REST_LINE : 0);

export function planRows(items: readonly RowText[], width: number, height: number): RowPlan {
  const valueWidth = Math.max(30, ...items.map(({ value }) => Math.ceil(figureWidth(value, VALUE_SIZE))));
  const roomFor: Record<RowForm, number> = {
    tall: width - valueWidth - ROW_SPACE,
    stacked: width,
    low: width - valueWidth - BAR_WIDTH - ROW_SPACE * 2,
    bare: width - valueWidth - ROW_SPACE,
    // Two lines break between words, so they hold less than twice as much.
    wrapped: (width - valueWidth - ROW_SPACE) * 1.7,
  };
  const fits = (item: RowText, form: RowForm) =>
    textWidth(item.name, NAME_SIZE) + (item.marked ? MARK_WIDTH : 0) <= roomFor[form];
  for (const form of ["tall", "stacked", "low", "bare"] as const) {
    const forms = items.map(() => form);
    if (items.every((item) => fits(item, form)) && used(forms) <= height) return { forms, rest: 0, valueWidth };
  }
  // Not everything fits. The first name is the answer, so it is readable, and the others take a line each, or two where a name needs them.
  const forms: RowForm[] = items.map((item, index) => (index > 0 ? (fits(item, "bare") ? "bare" : "wrapped") : fits(item, "tall") ? "tall" : "stacked"));
  if (used(forms) <= height) return { forms, rest: 0, valueWidth };
  // To name them all says more than one bar.
  const names = items.map((item): RowForm => (fits(item, "bare") ? "bare" : "wrapped"));
  if (used(names) <= height) return { forms: names, rest: 0, valueWidth };
  if (forms.length > 0 && rowHeights[forms[0]] > height) forms[0] = "bare";
  while (forms.length > 1 && used(forms) + ROW_GAP + REST_LINE > height) forms.pop();
  return { forms, rest: items.length - forms.length, valueWidth };
}

/** The height that shows `items` in full with their bars. */
export const wantedHeight = (count: number): number => count * rowHeights.tall + Math.max(0, count - 1) * ROW_GAP;

/** Divides `height` between parts: each gets what it wants, or an equal part of what the smaller ones leave. */
export function divide(wanted: readonly number[], height: number): number[] {
  const given = wanted.map(() => 0);
  const order = wanted.map((_, index) => index).sort((a, b) => wanted[a] - wanted[b]);
  let left = height;
  order.forEach((index, at) => {
    given[index] = Math.min(wanted[index], left / (order.length - at));
    left -= given[index];
  });
  return given;
}
