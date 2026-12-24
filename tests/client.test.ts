import { expect, test } from "nsh/test";
import { normalizeError } from "../src/api/client";
import { failures } from "./engine-sentences";

const rejection = (body: unknown): Error => new Error(JSON.stringify(body));

test("an error of the core comes back whole", () => {
  const error = normalizeError(
    rejection({
      code: "invalid",
      message: "Choose an endpoint to run on.",
      fields: [{ field: "config.providerId", message: "The endpoint was deleted." }],
      remoteText: null,
    }),
  );
  expect(error.code).toBe("invalid");
  expect(error.message).toBe("Choose an endpoint to run on.");
  expect(error.fields).toEqual([{ field: "config.providerId", message: "The endpoint was deleted." }]);
  expect(error.remoteText).toBe(null);
});

test("an error says what exactly went wrong and which host it is about and what was held back from it, or null", () => {
  const known = { code: "invalid", message: "Enter the key.", fields: [], remoteText: null };
  const refused = { reason: "stored_key_new_host", host: "new.example:8080" };
  for (const heldBack of ["key", "headers", "both"]) {
    const error = normalizeError(rejection({ ...known, ...refused, heldBack }));
    expect({ reason: error.reason, host: error.host, heldBack: error.heldBack }).toEqual({ ...refused, heldBack });
  }
  const without = normalizeError(rejection(known));
  expect([without.reason, without.host, without.heldBack]).toEqual([null, null, null]);
});

test("an endpoint's own words stay apart from the message, and as they are", () => {
  const error = normalizeError(
    rejection({ code: "provider", message: failures.reported, fields: [], remoteText: "No provider left" }),
  );
  expect(error.message).toBe(failures.reported);
  expect(error.remoteText).toBe("No provider left");
});

test("anything else is an internal error with its text", () => {
  const error = normalizeError(new Error("The bridge is closed."));
  expect(error.code).toBe("internal");
  expect(error.message).toBe("The bridge is closed.");
  expect(normalizeError("").message).toBe("The request failed. Try again.");
});
