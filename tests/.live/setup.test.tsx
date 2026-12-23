/**
 * Setting up a simulation on the real core, from an empty data folder. Run it as `core.test.tsx` says, with a
 * folder of its own. No model answers here: the endpoint's address has no server, so the run fails, which is
 * what the last steps look for.
 */
import { expect, open, test } from "nsh/test";
import { shoot } from "../shoot";
import { choose } from "../open-fake";
import { refused } from "../setup/fill";

const QUESTION = "What do you want to find out?";
const row = (name: string): string => `role:treeitem[${name}]`;

test("from a first run to a run, a failure, and a copy", async () => {
  const app = await open("../../App.tsx", { platform: "linux", width: 1180, height: 780 });
  await app.waitFor("role:button[Add endpoint…]", { timeout: 20_000 });

  // An endpoint, with the core's own problems at its fields.
  await app.press("role:button[Add endpoint…]");
  await app.press("id:endpoint-preset");
  await choose(app, "role:option[Custom endpoint]");
  await app.press("id:endpoint-save");
  await app.waitFor("text:/^Enter a full URL/");
  await app.type("id:endpoint-name", "Nobody home");
  await app.type("id:endpoint-url", "http://127.0.0.1:9/v1");
  await app.press("role:button[Test connection]");
  await app.waitUntil(() => app.shows("role:button[Test connection]") && app.enabled("role:button[Test connection]"), { timeout: 30_000 });
  await app.type("id:endpoint-model-input", "none");
  await app.press("text:Use “none”");
  await app.press("id:endpoint-save");
  await app.waitFor("id:endpoint-save", { state: "gone" });

  // A setup, with the core's estimate.
  await app.waitFor("id:sidebar-new-simulation");
  await app.press("id:sidebar-new-simulation");
  await app.waitFor("text:/model calls/");
  await app.waitFor("text:/^About 164–336 model calls and \\d+,000 tokens$/", { timeout: 20_000 });
  // The core's own check of what a run needs, at the field, with no draft left behind.
  await app.press("id:setup-run");
  await refused(app, "text:Write the question you want answered.");
  expect(app.count("label:Not run yet")).toBe(0);
  await app.type(`label:${QUESTION}`, "Will members renew if the fee goes from $40 to $55?");
  await app.press("role:button[Add factor]");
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

  // A new name from the sidebar raises the revision. The open form takes it in and saves on without asking.
  await app.press("id:page-menu");
  await choose(app, "role:menuitem[Rename…]");
  await app.type("id:name-field", "Fee rise");
  await app.keyboard.press("enter");
  await app.waitFor(row("Fee rise"));
  await app.type("id:setup-question", " Why?");
  await app.press("role:button[Save draft]");
  await app.waitFor("text:Draft saved");
  expect(app.shows("role:dialog")).toBe(false);

  // The core turns the run down only after it has started.
  await app.waitFor("id:setup-run");
  await app.press("id:setup-run");
  await app.waitFor("label:/^Failed/", { timeout: 60_000 });
  await shoot(app, "setup-live-failed");

  await app.press("id:page-menu");
  await choose(app, "role:menuitem[Duplicate]");
  await app.waitFor("label:Value of Annual fee");
  expect(app.count("label:Not run yet")).toBe(1);
  // The copy of a draft that ran is saved twice without a word about a change made elsewhere.
  for (const more of [" Again?", " And again?"]) {
    await app.type("id:setup-question", more);
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Draft saved");
    expect(app.shows("role:dialog")).toBe(false);
  }

  // So is the setup of the one that ran, whose start raised its revision, and it starts again.
  await app.press(row("Fee rise"));
  await app.waitFor("role:button[Run again…]");
  await app.press("id:page-menu");
  await choose(app, "role:menuitem[Edit Setup]");
  await app.waitFor("id:setup-question");
  await app.type("id:setup-question", " Really?");
  await app.press("role:button[Save draft]");
  await app.press("role:button[Delete and save]");
  await app.waitFor("text:Draft saved");
  await app.press("id:setup-run");
  await app.waitFor("label:/^Failed/", { timeout: 60_000 });
  expect(app.shows("text:This setup was changed somewhere else")).toBe(false);
}, 180_000);
