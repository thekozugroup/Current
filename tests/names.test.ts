/** How the sidebar cuts the names of simulations that start alike. */
import { expect, test } from "nsh/test";
import { partsOfName, shortForms } from "../src/shell/names";

test("names that start alike keep the words that tell them apart", () => {
  expect(partsOfName("Close the street all week", ["Close the street at weekends"])).toEqual({ start: "Close the street", end: "all week" });
  expect(partsOfName("Close the street at weekends", ["Close the street all week", "Close it at night"])).toEqual({ start: "Close the street", end: "at weekends" });
  // The words that differ from every one of them, not only from the nearest.
  expect(partsOfName("Raise the price to $49 now", ["Raise the price to $49 later", "Raise the price to $59 now"])).toEqual({ start: "Raise the price to", end: "$49 now" });
});

test("an end is short and starts at a word", () => {
  expect(partsOfName("Close the street only while the market is on", ["Close the street all week"])).toEqual({ start: "Close the street only while the", end: "market is on" });
  expect(partsOfName("Close the streets-near-the-old-harbour", ["Close the street all week"])).toBe(null);
});

test("any other name is cut at its end", () => {
  expect(partsOfName("Close the street all week", ["Close it at night"])).toBe(null);
  expect(partsOfName("Close the street all week", ["Close the street all week"])).toBe(null);
});

test("a name is made shorter a letter at a time, without a space before the dots", () => {
  expect(shortForms("To the park", { start: "To the", end: "park" })).toEqual(["To the park", "To th… park", "To t… park", "To… park", "T… park"]);
});
