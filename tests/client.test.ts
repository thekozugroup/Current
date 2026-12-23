import { expect, test } from "nsh/test";
import { normalizeError } from "../src/api/client";

const rejection = (body: unknown): Error => new Error(JSON.stringify(body));

test("an error of the core comes back whole, in the window's words", () => {
  const error = normalizeError(
    rejection({
      code: "invalid",
      message: "Choose a provider to run on.",
      fields: [{ field: "config.providerId", message: "The provider was deleted." }],
    }),
  );
  expect(error.code).toBe("invalid");
  expect(error.message).toBe("Choose an endpoint to run on.");
  expect(error.fields).toEqual([{ field: "config.providerId", message: "The endpoint was deleted." }]);
});

test("anything else is an internal error with its text", () => {
  const error = normalizeError(new Error("The bridge is closed."));
  expect(error.code).toBe("internal");
  expect(error.message).toBe("The bridge is closed.");
  expect(normalizeError("").message).toBe("The request failed. Try again.");
});
