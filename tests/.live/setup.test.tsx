/**
 * Setting up a simulation on the real core, from an empty data folder. Run it as `core.test.tsx` says, with a
 * folder of its own. No model answers here: the endpoint's address has no server, so the run fails, which is
 * what the last steps look for.
 */
import { expect, open, test } from "nsh/test";
import { shoot } from "../shoot";

const QUESTION = "What do you want to find out?";
const row = (name: string): string => `role:treeitem[${name}]`;

test("from a first run to a run, a failure, and a copy", async () => {
  const app = await open("../../App.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.waitFor("role:button[Add endpoint…]", { timeout: 20_000 });

  // An endpoint, with the core's own problems at its fields.
  await app.press("role:button[Add endpoint…]");
  await app.press("id:endpoint-preset");
  await app.press("role:option[Custom endpoint]");
  await app.press("id:endpoint-save");
  await app.waitFor("text:/^Enter a full URL/");
  await app.type("id:endpoint-name", "Nobody home");
  await app.type("id:endpoint-url", "http://127.0.0.1:9/v1");
  await app.press("role:button[Test connection]");
  await app.waitUntil(() => app.enabled("role:button[Test connection]"), { timeout: 30_000 });
  await app.type("id:endpoint-model-input", "none");
  await app.press("text:Use “none”");
  await app.press("id:endpoint-save");
  await app.waitFor("id:endpoint-save", { state: "gone" });

  // A setup, with the core's estimate.
  await app.waitFor("id:sidebar-new-simulation");
  await app.press("id:sidebar-new-simulation");
  await app.waitFor("text:/model calls/");
  await app.type(`label:${QUESTION}`, "Will members renew if the fee goes from $40 to $55?");
  await app.type("label:Name of factor 1", "Annual fee");
  await app.type("label:Value of Annual fee", "$55");
  await app.press("role:button[Add segment]");
  await app.type("label:Name of segment 1", "Members");
  await app.waitFor("text:24 people");
  await app.press("role:button[Save draft]");
  await app.waitFor(row("Will members renew if the fee goes from $40 to $55"));
  await app.waitFor("label:Value of Annual fee");
  expect(app.value("label:Value of Annual fee")).toBe("$55");
  await shoot(app, "setup-live-draft");

  // The core turns the run down only after it has started.
  await app.waitFor("id:setup-run");
  await app.press("id:setup-run");
  await app.waitFor("label:/^Failed/", { timeout: 60_000 });
  await shoot(app, "setup-live-failed");

  await app.press("id:page-menu");
  await app.press("role:menuitem[Duplicate]");
  await app.waitFor("label:Value of Annual fee");
  expect(app.count("label:Not run yet")).toBe(1);
}, 180_000);
