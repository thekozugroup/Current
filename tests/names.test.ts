/** How the sidebar cuts the names of simulations that start alike. */
import { describe, expect, test } from "nsh/test";
import { formsFor, partsOfName } from "../src/shell/names";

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

describe("the forms a name can take in a row", () => {
  const start = "Close the street all day";
  const formsIn = (room: number, start: string) => formsFor(`${start} at weekends`, { start, end: "at weekends" }, room, 13);

  test("lose letters of the start only, without a space before the dots", () => {
    const { unsure, sure } = formsIn(150, start);
    expect(unsure.length > 1).toBe(true);
    for (const form of [...unsure, sure]) {
      const [kept, end] = form.split("… ");
      expect([start.startsWith(kept!), kept!.trimEnd() === kept, end]).toEqual([true, true, "at weekends"]);
    }
    const lengths = [...unsure, sure].map((form) => form.length);
    expect(lengths).toEqual([...lengths].sort((a, b) => b - a));
  });

  test("are the whole name alone where there is room for it, and its first letter at least where there is none", () => {
    expect(formsIn(1_000, start)).toEqual({ unsure: [], sure: `${start} at weekends` });
    expect(formsIn(10, start)).toEqual({ unsure: [], sure: "C… at weekends" });
  });

  test("are few however long the name is", () => {
    const most = Math.max(...[80, 150, 250, 400].map((room) => formsIn(room, "Close the street all day ".repeat(5).trim()).unsure.length));
    expect(most <= 30).toBe(true);
  });
});
