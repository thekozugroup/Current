import type { Band, Bands, OpinionPoint } from "../api/types";
import { bandOrder, changeText, ofTotal, percent, pointName, isEmpty } from "./format";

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

/** Which labels of a row fit without touching: the first and the last always, the others from the left. */
export function fittingLabels(boxes: readonly { center: number; width: number }[], gap: number): boolean[] {
  const last = boxes.length - 1;
  let end = -Infinity;
  const lastStart = last > 0 ? boxes[last].center - boxes[last].width / 2 : Infinity;
  return boxes.map(({ center, width }, at) => {
    const start = center - width / 2;
    const fits = at === 0 || at === last || (start >= end + gap && center + width / 2 <= lastStart - gap);
    if (fits) end = center + width / 2;
    return fits;
  });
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
  isEmpty(point.bands.support) ? `${pointName(point)}: no answers` : `${pointName(point)}: ${bandOrder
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
    if (index > 0 && has[index - 1]) found.at(-1)!.push(index);
    else found.push([index]);
  });
  return found;
}
