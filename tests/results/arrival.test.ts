/** Which change of page a request for the focus belongs to. */
import { expect, test } from "nsh/test";
import { askFor, holdAsked, wasAsked } from "../../src/state/arrival";

test("a request for the focus is for the next change of page, also when that is put off", () => {
  askFor("person", "a");
  const goOn = holdAsked();
  expect(wasAsked("person", "a")).toBe(false);
  goOn();
  expect(wasAsked("person", "b")).toBe(false);
  expect(wasAsked("person", "a")).toBe(true);
  expect(wasAsked("person", "a")).toBe(false);
});

test("a request that its change of page left unanswered is not for a later one", async () => {
  askFor("person", "a");
  holdAsked()();
  // Two changes in one press are one.
  holdAsked()();
  await new Promise<void>((resolve) => setTimeout(resolve, 5));
  holdAsked()();
  expect(wasAsked("person", "a")).toBe(false);
});
