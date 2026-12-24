import type { Band, Bands, OpinionPoint } from "../api/types";
import { bandOrder, ofTotal, pointName, isEmpty } from "./format";
import { changeText, percent } from "../ui/numbers";

/** Moves labels apart that would overlap, keeping their order and staying between `from` and `to`. */
export function spreadLabels(centers: readonly number[], gap: number, from: number, to: number): number[] {
  const placed: number[] = [];
  for (const center of centers) placed.push(Math.max(center, (placed.at(-1) ?? from - gap / 2) + gap));
  let limit = to - gap / 2;
  for (let at = placed.length - 1; at >= 0; at--) {
    placed[at] = Math.min(placed[at], limit);
    limit = placed[at] - gap;
  }
  return placed;
}

/** The middle of each band's part of a full stack, from the top, as shares of its height. */
export function bandCenters(bands: Bands): number[] {
  let top = 0;
  return bandOrder.map((band) => {
    const middle = top + bands[band].share / 2;
    top += bands[band].share;
    return middle;
  });
}

const LABEL_SPACE = 8;
const steps = [1, 2, 3, 4, 5, 10, 20, 50];

/** A label of an axis: the point it is for, its words and the middle of them. */
export interface AxisLabel {
  index: number;
  text: string;
  center: number;
}

/**
 * The labels under the points of a run: its ends by name, and rounds at a regular step, the first of them as "Round 2"
 * so that the numbers after it can be read as rounds. `x` is where each point is, and the labels stay between `left`
 * and `right`.
 */
export function axisLabels(
  points: readonly OpinionPoint[],
  x: readonly number[],
  [left, right]: readonly [number, number],
  widthOf: (text: string) => number,
): AxisLabel[] {
  const inside = (index: number, text: string): AxisLabel => {
    const half = widthOf(text) / 2;
    return { index, text, center: Math.min(Math.max(x[index], left + half), right - half) };
  };
  const apart = (a: AxisLabel, b: AxisLabel) =>
    Math.abs(b.center - a.center) >= (widthOf(a.text) + widthOf(b.text)) / 2 + LABEL_SPACE;
  const ends = (short: boolean): AxisLabel[] =>
    points.flatMap((point, index) =>
      point.stage === "round" ? [] : [inside(index, short ? pointName(point).split(" ")[0] : pointName(point))],
    );
  const rounds = points.flatMap(({ stage, round }, index) => (stage === "round" ? [{ round, index }] : []));

  for (const step of steps) {
    for (const short of [false, true]) {
      for (let start = 0; start < Math.min(step, rounds.length); start++) {
        const named = ends(short);
        const numbers = rounds
          .filter((_, at) => at >= start && (at - start) % step === 0)
          .map(({ round, index }, at) => inside(index, at === 0 ? `Round ${round}` : String(round)));
        const last = points.at(-1)?.stage === "round" ? undefined : named.at(-1);
        const highest = numbers.at(-1);
        // The last number gives way to the name of the end.
        if (last && highest && numbers.length > 1 && !apart(highest, last)) numbers.pop();
        const labels = [...named, ...numbers].sort((a, b) => a.index - b.index);
        if (labels.every((label, at) => at === 0 || apart(labels[at - 1], label))) return labels;
      }
    }
  }
  const named = ends(true);
  return named.every((label, at) => at === 0 || apart(named[at - 1], label)) ? named : named.slice(0, 1);
}

/** The point of `xs` nearest to `x`. */
export function nearest(xs: readonly number[], x: number): number {
  let best = 0;
  xs.forEach((at, index) => {
    if (Math.abs(at - x) < Math.abs(xs[best] - x)) best = index;
  });
  return best;
}

const inWords: Record<Band, string> = { support: "supported", neutral: "were neutral about", oppose: "opposed" };

/** One point's three shares in words. */
export const pointSummary = (point: OpinionPoint): string =>
  isEmpty(point.bands.support) ? `${pointName(point)}: no clear answers` : `${pointName(point)}: ${bandOrder
    .map((band) => `${percent(point.bands[band].share)} (${ofTotal(point.bands[band])}) ${inWords[band]} it`)
    .join(", ")}`;

/** The chart in sentences, for people who do not see it. */
export function opinionSummary(points: readonly OpinionPoint[]): string {
  const first = points[0];
  const last = points[points.length - 1];
  if (points.length < 2) return `${pointSummary(first)}.`;
  if (isEmpty(first.bands.support) || isEmpty(last.bands.support)) return `${pointSummary(first)}. ${pointSummary(last)}.`;
  const change = last.bands.support.share - first.bands.support.share;
  return `${pointSummary(first)}. ${pointSummary(last)}. Support over the run: ${changeText(change).toLowerCase()}.`;
}

/** The stretches of a line that have values, as positions, so that a point without one leaves a gap. */
export function stretches(has: readonly boolean[]): number[][] {
  const found: number[][] = [];
  has.forEach((one, index) => {
    if (!one) return;
    const last = found.at(-1);
    if (last && has[index - 1]) last.push(index);
    else found.push([index]);
  });
  return found;
}
