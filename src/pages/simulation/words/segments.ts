/** How the segments differ, in a few words. */
import type { SegmentResult } from "../../../api/types";
import { isEmpty, ofTotal } from "../../../viz/format";
import { inPoints, percent } from "../../../ui/numbers";
import { chanceNote } from "../../../viz/noise";
import type { Reading } from "./reading";

/** Why there is nothing about segments: the setup had none. */
export const noSegments = "No segments in this simulation";

/** The segments with the most and the least support, of `compared` that have any clear views. */
export interface Gap {
  most: SegmentResult;
  least: SegmentResult;
  compared: number;
}

/** The widest gap in support, unless there is no difference to name. */
export function widestGap(segments: readonly SegmentResult[]): Gap | null {
  const sorted = segments.filter(({ bands }) => !isEmpty(bands.support)).sort((a, b) => b.bands.support.share - a.bands.support.share);
  const [most, least] = [sorted[0], sorted.at(-1)];
  return most && least && most.bands.support.share > least.bands.support.share ? { most, least, compared: sorted.length } : null;
}

/**
 * How much wider than between two segments the widest of all gaps is by chance, by how many segments there are: the
 * 95% points of the studentized range over that of two. Without it one of many gaps would nearly always stand out.
 */
const widestByChance = [1, 1, 1, 1.2, 1.31, 1.39, 1.45, 1.5, 1.55, 1.58, 1.61, 1.64, 1.67];

/** Whether a gap is wider than segments of these sizes would show by chance, from the intervals the engine gives. */
export function isBeyondChance({ most, least, compared }: Gap): boolean {
  const [top, bottom] = [most.bands.support, least.bands.support];
  const byChance = Math.hypot(top.share - top.low, bottom.high - bottom.share);
  return top.share - bottom.share > byChance * widestByChance[Math.min(compared, widestByChance.length - 1)];
}

/** Said of differences between segments that sizes like theirs can show by chance. */
export const gapsMayBeChance = "The differences between segments may be chance.";

/** Said of the same where people are missing from a side. */
export const someMissing = "Too many views are missing to compare the segments.";

/** The gap between the segments, which is only told as one where it is more than chance. */
export function readSegments(segments: readonly SegmentResult[], now: string | null): Reading {
  const gap = widestGap(segments);
  if (!gap) return { figure: "0", unit: "points", meaning: "Same support in every segment", note: now ?? "" };
  const { most, least } = gap;
  // Too few people for a percentage, so the counts stand for themselves.
  const counts = most.countsOnly || least.countsOnly;
  const supportOf = ({ bands }: SegmentResult) => (counts ? ofTotal(bands.support) : percent(bands.support.share));
  // Whoever is missing from one of the two could close the gap.
  const doubted = most.responses.inDoubt || least.responses.inDoubt;
  if (doubted || !isBeyondChance(gap)) {
    return {
      figure: String(segments.length),
      unit: "segments",
      meaning: "No clear difference",
      note: now ?? (doubted ? "Some views are missing" : "Gaps may be chance"),
      shortNote: doubted ? "Views are missing" : chanceNote,
      tooltip: `${doubted ? someMissing : gapsMayBeChance} Most support: ${most.name}, ${supportOf(most)}. Least: ${least.name}, ${supportOf(least)}.`,
    };
  }
  const points = inPoints(most.bands.support.share - least.bands.support.share);
  return {
    figure: counts ? String(most.bands.support.count) : String(points),
    unit: counts ? `of ${most.bands.support.total}` : points === 1 ? "point" : "points",
    meaning: counts ? `${most.name} support it most` : `${most.name} over ${least.name}`,
    note: counts ? `Least: ${supportOf(least)}` : `${supportOf(most)} and ${supportOf(least)} support`,
    tooltip: `Most support: ${most.name}. Least: ${least.name}.`,
  };
}
