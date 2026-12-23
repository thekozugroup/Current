/** How numbers are written on screen, in the language the tests run in. */
import { expect, test } from "nsh/test";
import { changeText, counted, decimal, exact, exactPercent, people, percent, plain, signedPoints, whole } from "../../src/ui/numbers";

test("numbers are written as the system writes them, with a true minus", () => {
  expect(whole(1234567)).toBe("1,234,567");
  expect(decimal(0.5, 2)).toBe("0.50");
  expect(percent(0.544)).toBe("54%");
  expect(exactPercent(0.335)).toBe("33.5%");
  expect(percent(1)).toBe("100%");
  expect(plain(7)).toBe("7");
  expect(exact(0.75)).toBe("0.75");
  expect(plain(-3)).toBe("\u22123");
  expect(signedPoints(-0.09)).toBe("\u22129");
  expect(changeText(0.18)).toBe("+18 points");
  expect(changeText(0.01)).toBe("+1 point");
  expect(people(1)).toBe("1 person");
  expect(counted(1200, "model", "models")).toBe("1,200 models");
});
