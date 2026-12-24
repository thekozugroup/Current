/** What a comparison says, and which two simulations it starts with. */
import { expect, test } from "nsh/test";
import type { Comparison, NotComparedReason, Responses, ScaleDelta, ShareDelta, SimulationSummary } from "../../src/api/types";
import {
  differenceNote,
  leftOutReason,
  meanText,
  missingText,
  needsNote,
  readingNote,
  scaleDifference,
  shareDifference,
  sideText,
  unusableText,
  verdict,
} from "../../src/pages/space/comparison-words";
import { latestPair, pairOf } from "../../src/pages/space/comparing";
import { shareOf } from "./engine-rules";

const names = { from: "All week", to: "Weekends" };
const all: Responses = { asked: 24, clear: 24, unclear: 0, noReply: 0, notReached: 0, inDoubt: false };
const few: Responses = { ...all, clear: 23, unclear: 1 };
const some: Responses = { ...all, clear: 13, unclear: 10, noReply: 1, inDoubt: true };
const both = { a: all, b: all };
const share: ShareDelta = { a: shareOf(6, 24), b: shareOf(23, 24), delta: 0.71, low: 0.45, high: 0.84, clear: true };
const scale = {
  prompt: "How fair is it?", min: 0, max: 10, decimals: 1, a: 6.7, b: 6.3, responses: both, caveat: null, delta: -0.4, low: -1.43, high: 0.6, clear: false,
} satisfies ScaleDelta;

test("a comparison says whether chance could have made the difference, and when answers are missing", () => {
  expect(verdict(share, { clear: true, hidden: null }, both, null)).toBe("Larger than chance among these people would explain");
  expect(verdict(share, { clear: false, hidden: null }, both, null)).toBe("The difference could be chance");
  expect(verdict(share, { clear: false, hidden: null }, both, "partialRun")).toBe("The difference could be chance. At least one of the runs did not finish");
  expect(verdict(share, { clear: true, hidden: null }, { a: all, b: few }, null)).toBe("Larger than chance among these people would explain, counting clear answers only");
  expect(verdict(share, { clear: false, hidden: null }, { a: all, b: some }, "missingAnswers")).toBe("Too many answers are missing to call this a clear difference");
});

test("every difference has its interval and whether it could be chance beside it", () => {
  const found = shareDifference(share)!;
  expect(found).toEqual({ change: "+71 points", interval: "+45 to +84", clear: true, hidden: null });
  expect(differenceNote(found, null)).toBe("+45 to +84, more than chance");
  expect(differenceNote({ ...found, clear: false }, null)).toBe("+45 to +84, could be chance");
  // The line over the table says why nothing is clear here.
  expect(differenceNote({ ...found, clear: false }, "missingAnswers")).toBe("+45 to +84");
  expect(shareDifference({ ...share, delta: 0 })?.change).toBe("No difference");
  expect(shareDifference({ ...share, delta: null, low: null, high: null })).toBe(null);
  expect(sideText(shareOf(0, 0))).toBe("None clear");
});

test("where there is no difference, the line under it says how large one may not show", () => {
  const none = (low: number, high: number) => shareDifference({ ...share, delta: 0, low, high, clear: false })!;
  expect(verdict(share, none(-0.24, 0.24), both, null)).toBe("With 24 people in each, a difference of up to 24 points may not show");
  expect(verdict(share, none(-0.004, 0.012), both, null)).toBe("With 24 people in each, a difference of up to 1 point may not show");
  expect(verdict(share, none(-0.002, 0.002), both, null)).toBe("With 24 people in each, a difference of less than 1 point may not show");
  expect(verdict(share, none(-0.24, 0.24), { a: all, b: few }, null)).toBe("With 24 clear answers in each, a difference of up to 24 points may not show");
  expect(verdict(share, none(-0.24, 0.24), both, "partialRun")).toBe("With 24 people in each, a difference of up to 24 points may not show. At least one of the runs did not finish");
  expect(verdict(share, none(-0.24, 0.24), { a: all, b: some }, "missingAnswers")).toBe("Too many answers are missing to call this a clear difference");
  const uneven = { a: shareOf(12, 24), b: shareOf(14, 28) };
  expect(verdict(uneven, none(-0.24, 0.24), both, null)).toBe("With 24 and 28 people, a difference of up to 24 points may not show");
  expect(verdict(uneven, none(-0.24, 0.24), { a: all, b: few }, null)).toBe("With 24 and 28 clear answers, a difference of up to 24 points may not show");
  expect(differenceNote(none(-0.24, 0.24), null)).toBe("−24 to +24");
  expect(differenceNote(none(-0.24, 0.24), "missingAnswers")).toBe("−24 to +24");
  expect(differenceNote(scaleDifference({ ...scale, delta: 0.02, low: -0.9, high: 0.94 })!, null)).toBe("−0.9 to +0.9");
});

test("a difference that is more than chance never shows 0 as an end of its interval", () => {
  const points = (delta: number, low: number, high: number, clear = true) => {
    const found = shareDifference({ ...share, delta, low, high, clear })!;
    return `${found.change}: ${differenceNote(found, null)}`;
  };
  expect(points(0.12, 0.003, 0.24)).toBe("+12 points: +0.3 to +24, more than chance");
  expect(points(-0.12, -0.24, -0.0004)).toBe("−12 points: −24 to −0.04, more than chance");
  // Less than the engine sends has no number.
  expect(points(0.12, 0, 0.24)).toBe("+12 points: above 0 to +24, more than chance");
  expect(points(-0.12, -0.24, 0)).toBe("−12 points: −24 to below 0, more than chance");
  expect(points(0.004, 0.001, 0.007)).toBe("+0.4 points: +0.1 to +1, more than chance");
  // Where chance is not ruled out, 0 is in the interval and stays.
  expect(points(0.12, -0.003, 0.24, false)).toBe("+12 points: 0 to +24, could be chance");
  expect(points(0.01, -0.005, 0.125, false)).toBe("+1 point: −1 to +13, could be chance");
  expect(points(-0.001, -0.125, 0.12, false)).toBe("No difference: −13 to +12");
  expect(scaleDifference({ ...scale, delta: 0.7, low: 0.04, high: 1.35, clear: true })?.interval).toBe("+0.04 to +1.4");
  expect(scaleDifference({ ...scale, delta: -0.7, low: -1.35, high: -0.04, clear: true })?.interval).toBe("−1.4 to −0.04");
  expect(scaleDifference({ ...scale, delta: 0.7, low: -0.04, high: 1.44, clear: false })?.interval).toBe("0.0 to +1.4");
});

test("a scale is compared by its means, in its own unit, with the people behind each", () => {
  expect(scaleDifference(scale)).toEqual({ change: "−0.4", interval: "−1.4 to +0.6", clear: false, hidden: null });
  expect(scaleDifference({ ...scale, delta: 0 })?.change).toBe("No difference");
  expect(scaleDifference({ ...scale, delta: null, low: null, high: null })).toBe(null);
  expect(meanText(6.7, all, 1)).toBe("6.7 · 24 of 24");
  expect(meanText(-0.5, few, 1)).toBe("−0.5 · 23 of 24");
  expect(meanText(null, some, 1)).toBe("None clear");
});

test("a comparison explains itself only where the line under the difference is not enough", () => {
  const factor = { name: "Fee", a: "$40", b: "$55" };
  const plain = {
    factors: [factor], otherDifferences: [], caveat: null, supportResponses: both, decisions: [], scales: [scale], notCompared: [],
    unusable: { a: false, b: false }, note: "All of it.", chanceNote: "Chance.",
  } as unknown as Comparison;
  expect(needsNote(plain)).toBe(false);
  expect(readingNote(plain)).toBe("Chance.");
  for (const other of [
    { factors: [factor, { ...factor, name: "Closure" }] },
    { factors: [] },
    { otherDifferences: ["Number of people"] },
    { caveat: "partialRun" as const },
    { unusable: { a: false, b: true } },
    { supportResponses: { a: all, b: { ...all, clear: 23, noReply: 1 } } },
    { scales: [{ ...scale, responses: { a: few, b: all } }] },
  ]) {
    expect(needsNote({ ...plain, ...other })).toBe(true);
    expect(readingNote({ ...plain, ...other })).toBe("All of it.");
  }
});

test("who is missing is said for each side, and that a run did not record it", () => {
  expect(missingText(both, names)).toBe("");
  expect(missingText({ a: few, b: some }, names)).toBe("1 of 24 left out in “All week” (1 unclear), 11 of 24 left out in “Weekends” (10 unclear, 1 no reply).");
  expect(missingText({ a: null, b: all }, names)).toBe("Missing answers were not recorded in “All week”.");
});

test("a side that must not be used is named", () => {
  expect(unusableText({ a: false, b: false }, names)).toBe(null);
  expect(unusableText({ a: false, b: true }, names)).toBe("Do not use this comparison. The result of “Weekends” is not usable.");
  expect(unusableText({ a: true, b: true }, names)).toBe("Do not use this comparison. Neither result is usable.");
});

test("every question that is not compared has a reason in words", () => {
  const reason = (kind: NotComparedReason) => leftOutReason({ prompt: "Why?", reason: kind, message: "" }, names);
  expect(reason("open")).toBe("Answers in free text are not compared");
  expect(reason("onlyInFirst")).toBe("Only “All week” asks this");
  expect(reason("onlyInSecond")).toBe("Only “Weekends” asks this");
  const others: NotComparedReason[] = ["differentKind", "differentScale", "differentOptions", "noFinalPoll"];
  expect(new Set(others.map(reason)).size).toBe(4);
});

test("the comparison starts with the two newest runs, the newest as what the change led to", () => {
  const run = (id: string, finishedAt: string) => ({ id, finishedAt }) as SimulationSummary;
  const runs = [run("b", "2026-01-02"), run("c", "2026-01-03"), run("a", "2026-01-01")];
  expect(latestPair(runs)).toEqual({ from: "b", to: "c" });
  expect(latestPair([run("a", "2026-01-01")])).toBe(null);
  // Opened from a simulation, that one is compared with the newest other, the older first.
  expect(pairOf("a", runs)).toEqual({ from: "a", to: "c" });
  expect(pairOf("c", runs)).toEqual({ from: "b", to: "c" });
  expect(pairOf("a", [runs[2]])).toBe(null);
});

test("a run whose result must not be used is a side only when there is no other", () => {
  const run = (id: string, day: number, unusable?: boolean | null, original?: string) =>
    ({ id, finishedAt: `2026-01-0${day}`, headline: { unusable }, copiedFrom: original ? { id: original, name: original } : null }) as SimulationSummary;
  const [a, b, bad] = [run("a", 1, false), run("b", 2, false), run("bad", 3, true)];
  expect(latestPair([a, b, bad])).toEqual({ from: "a", to: "b" });
  // Not known is not a reason to pass one over.
  expect(latestPair([a, run("old", 4, null), run("older", 2), bad])).toEqual({ from: "older", to: "old" });
  // Neither being its original nor its copy makes up for it.
  expect(pairOf("copy", [a, bad, run("copy", 4, false, "bad")])).toEqual({ from: "a", to: "copy" });
  expect(pairOf("a", [a, b, run("bad", 3, true, "a")])).toEqual({ from: "a", to: "b" });
  // Asked for from itself, it is a side all the same, beside one that can be used.
  expect(pairOf("bad", [a, bad, run("worse", 4, true)])).toEqual({ from: "a", to: "bad" });
  expect(latestPair([a, bad])).toEqual({ from: "a", to: "bad" });
  expect(latestPair([bad, run("worse", 4, true)])).toEqual({ from: "bad", to: "worse" });
});

test("a copy is compared with its original first, whichever of them finished last", () => {
  const run = (id: string, finishedAt: string, original?: string) =>
    ({ id, finishedAt, copiedFrom: original ? { id: original, name: original } : null }) as SimulationSummary;
  const original = run("original", "2026-01-01");
  const other = run("other", "2026-01-02");
  const copy = run("copy", "2026-01-03", "original");
  expect(latestPair([original, other, copy])).toEqual({ from: "original", to: "copy" });
  expect(pairOf("original", [original, other, copy])).toEqual({ from: "original", to: "copy" });
  expect(pairOf("other", [original, other, copy])).toEqual({ from: "other", to: "copy" });
  const newest = run("newest", "2026-01-04");
  expect(pairOf("original", [original, copy, newest])).toEqual({ from: "original", to: "copy" });
  // Run again after its copy, it is still what came first.
  expect(pairOf("copy", [run("original", "2026-01-09"), other, copy])).toEqual({ from: "original", to: "copy" });
  // One that has not finished, or is gone, cannot be the other side.
  expect(pairOf("copy", [other, copy])).toEqual({ from: "other", to: "copy" });
});
