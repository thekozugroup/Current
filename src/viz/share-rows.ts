/** How a list of shares is laid out: how many lines its names take, and how many rows fit. */
import { safeWidth, textWidth } from "../ui/cut";
import { grown } from "../ui/text-size";

/**
 * Every row is the same in every widget: the name, a bar and the value on one line. `wrapped` gives a long name a
 * second line.
 */
export type RowForm = "line" | "wrapped";

const rowHeights: Record<RowForm, number> = { line: 16, wrapped: 32 };
const heightOf = (form: RowForm): number => grown(rowHeights[form]);
export const ROW_GAP = 6;
/** Between the last row and the line that says how many are left, which is no row. */
export const REST_GAP = 10;
/** The line that says how many are left. */
const restLine = (): number => grown(15);
/** How much of a widget the bars take, so that they are as long in every widget of a width. */
const BAR_PART = 0.25;
export const ROW_SPACE = 10;
/** A mark before the name, with the space after it. */
const MARK_WIDTH = 17;

const NAME_SIZE = 13;
const VALUE_SIZE = 12;
/** A value as wide as most, for which every list has room, so that the bars of widgets stand in one line. */
const USUAL_VALUE = "88% · 88";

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
  barWidth: number;
}

interface PlanOptions {
  /** Set where another line says how many are left, so that the list needs no room for that. */
  restElsewhere?: boolean;
}

/** The height of a list that is laid out by `plan`. */
export const planHeight = ({ forms, rest }: RowPlan, { restElsewhere }: PlanOptions = {}): number =>
  forms.reduce((sum, form) => sum + heightOf(form), 0) +
  Math.max(0, forms.length - 1) * ROW_GAP +
  (rest > 0 && !restElsewhere ? REST_GAP + restLine() : 0);

/** Plans the lists of one widget that share `height`: how many lines each name takes, and how many rows fit. */
export function planLists(lists: readonly (readonly RowText[])[], width: number, height: number, options: PlanOptions = {}): RowPlan[] {
  const values = [USUAL_VALUE, ...lists.flat().map(({ value }) => value)];
  const valueWidth = Math.max(...values.map((value) => Math.ceil(figureWidth(value, grown(VALUE_SIZE)))));
  const barWidth = Math.round(width * BAR_PART);
  const nameRoom = width - valueWidth - barWidth - ROW_SPACE * 2;
  const formOf = (item: RowText, measure = textWidth): RowForm =>
    measure(item.name, grown(NAME_SIZE)) + (item.marked ? MARK_WIDTH : 0) <= nameRoom ? "line" : "wrapped";
  const whole = lists.map((items): RowPlan => ({ forms: items.map((item) => formOf(item)), rest: 0, valueWidth, barWidth }));
  /** Leaves out the last rows of a list until the others fit. */
  const cut = (plan: RowPlan, room: number): RowPlan => {
    const forms = [...plan.forms];
    const now = (): RowPlan => ({ ...plan, forms, rest: plan.forms.length - forms.length });
    // Even the smallest place has one row, on one line where two do not fit.
    if (forms.length > 0 && heightOf(forms[0]) > room) forms[0] = "line";
    while (forms.length > 1 && planHeight(now(), options) > room) forms.pop();
    return now();
  };
  const given = divide(whole.map((plan) => planHeight(plan, options)), height);
  const first = whole.map((plan, index) => cut(plan, given[index]));
  // Rows do not always fill what they are given, so what is left goes to the first list that leaves some out.
  const short = first.findIndex(({ rest }) => rest > 0);
  const leftOf = (plans: readonly RowPlan[]) => height - plans.reduce((sum, plan) => sum + planHeight(plan, options), 0);
  const left = Math.max(0, leftOf(first));
  const plans = first.map((plan, index) => (index === short ? cut(whole[index], planHeight(plan, options) + left) : plan));
  // A name that only the wider font of some systems would cut gets its second line where that costs no row.
  let spare = leftOf(plans);
  return plans.map((plan, at) => ({
    ...plan,
    forms: plan.forms.map((form, row) => {
      const more = heightOf("wrapped") - heightOf("line");
      if (form === "wrapped" || spare < more || formOf(lists[at][row], safeWidth) === "line") return form;
      spare -= more;
      return "wrapped";
    }),
  }));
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
