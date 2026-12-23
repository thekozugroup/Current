import { expect, test } from "nsh/test";
import { isLocal } from "../../src/pages/settings/endpoints";

test("an endpoint is on this computer only by its host", () => {
  for (const url of ["http://localhost:11434/v1", "http://LOCALHOST", "http://127.0.0.1:9/v1", "http://127.1.2.3", "http://[::1]:8080/v1"]) {
    expect(isLocal(url)).toBe(true);
  }
  for (const url of [
    "https://api.openai.com/v1",
    "http://192.168.1.20:8080/v1",
    "http://localhost.example.com/v1",
    "http://127.0.0.1.example.com/v1",
    "http://localhost:80@example.com/v1",
    "https://example.com/localhost",
    "",
  ]) {
    expect(isLocal(url)).toBe(false);
  }
});
