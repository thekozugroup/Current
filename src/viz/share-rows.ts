/** How a list of shares is laid out: which form its rows take so that names can be read, and how many rows fit. */
import { safeWidth, textWidth } from "./Cut";

/**
 * The forms of a row, from the roomiest. `tall` has the name beside the value and the bar under both, `stacked` gives
 * the name a line of its own over the bar and the value, `folded` gives a long name two, `low` puts all three on one
 * line, `lowWrapped` does so with a long name on two, `bare` leaves out the bar, and `wrapped` is `bare` with a long name
 * on two lines.
 */
export type RowForm = "tall" | "stacked" | "folded" | "low" | "lowWrapped" | "bare" | "wrapped";

export const rowHeights: Record<RowForm, number> = { tall: 27, stacked: 34, folded: 50, low: 16, lowWrapped: 32, bare: 16, wrapped: 32 };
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
export const figureWidth = (text: string, size: number): number => safeWidth(text.replace(/1/g, "0"), size) + 3;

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
const usedHeight = ({ forms, rest }: RowPlan): number => used(forms) + (rest > 0 ? ROW_GAP + REST_LINE : 0);

interface PlanOptions {
  /** Shows fewer rows rather than none with a bar, and a long name over its bar rather than on two lines beside it. */
  bars?: boolean;
  /** Set where another line says how many are left, so that the list needs no room for that. */
  restElsewhere?: boolean;
}

/**
 * Plans the lists of one widget that share `height`. Its rows all have a bar or none has, as a bar on some would make
 * equal shares look different. They lose their bars where that shows more rows.
 */
export function planLists(lists: readonly (readonly RowText[])[], width: number, height: number, options: PlanOptions = {}): RowPlan[] {
  const all = lists.flat();
  const valueWidth = Math.max(30, ...all.map(({ value }) => Math.ceil(figureWidth(value, VALUE_SIZE))));
  const open = width - valueWidth - ROW_SPACE;
  const roomFor = { tall: open, stacked: width, low: open - BAR_WIDTH - ROW_SPACE, bare: open };
  const nameWidth = (item: RowText) => textWidth(item.name, NAME_SIZE) + (item.marked ? MARK_WIDTH : 0);
  const fits = (item: RowText, form: keyof typeof roomFor) => nameWidth(item) <= roomFor[form];
  const whole = (formOf: (item: RowText) => RowForm): RowPlan[] => lists.map((items) => ({ forms: items.map(formOf), rest: 0, valueWidth }));
  const sum = (heights: readonly number[]) => heights.reduce((total, one) => total + one, 0);
  const rowsOf = (plans: readonly RowPlan[]) => sum(plans.map(({ forms }) => forms.length));

  for (const form of ["tall", "stacked", "low"] as const) {
    const plans = whole(() => form);
    if (all.every((item) => fits(item, form)) && sum(plans.map(usedHeight)) <= height) return plans;
  }

  const restHeight = options.restElsewhere ? 0 : ROW_GAP + REST_LINE;
  /** Leaves out the last rows of a list until the others fit. */
  const cut = ({ forms, rest }: RowPlan, room: number): RowPlan => {
    const kept = [...forms];
    if (used(kept) > room) {
      if (kept.length > 0 && kept[0] === "wrapped" && rowHeights.wrapped > room) kept[0] = "bare";
      while (kept.length > 1 && used(kept) + restHeight > room) kept.pop();
    }
    return { forms: kept, rest: rest + forms.length - kept.length, valueWidth };
  };
  const taken = (plan: RowPlan) => used(plan.forms) + (plan.rest > 0 ? restHeight : 0);
  const cutAll = (plans: readonly RowPlan[]): RowPlan[] => {
    const given = divide(plans.map(taken), height);
    const first = plans.map((plan, index) => cut(plan, given[index]));
    // Rows do not always fill what they are given, so what is left goes to the first list that leaves some out.
    const short = first.findIndex(({ rest }) => rest > 0);
    if (short < 0) return first;
    const left = height - sum(first.map(taken));
    return first.map((plan, index) => (index === short ? cut(plans[index], taken(plan) + Math.max(0, left)) : plan));
  };
  // Two lines break between words, so they hold less than twice as much.
  const reach = options.bars ? 1 : 1.7;
  const beside = all.every((item) => nameWidth(item) <= roomFor.low * reach);
  const barred = cutAll(
    whole((item) => (beside ? (fits(item, "low") ? "low" : "lowWrapped") : fits(item, "stacked") ? "stacked" : "folded")),
  );
  if (options.bars) return barred;
  const names = cutAll(whole((item) => (fits(item, "bare") ? "bare" : "wrapped")));
  return rowsOf(barred) >= rowsOf(names) && sum(barred.map(taken)) <= height ? barred : names;
}

/** The plan of a widget's only list. */
export const planRows = (items: readonly RowText[], width: number, height: number, options?: PlanOptions): RowPlan =>
  planLists([items], width, height, options)[0];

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
