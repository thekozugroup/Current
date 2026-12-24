import { describe, expect, open, test, type App } from "nsh/test";
import type { Setting } from "../FakeApp";
import { choose, headless, onPlatform, openFake } from "../open-fake";

/** The shared dialog: which button Return and Escape press, in each of its forms. */
describe("a popup that closes", () => {
  // A step ends well within the fade of a menu, so what is there right after it is what a slow computer shows.
  test("has nothing left to choose or read out from that moment, and the next one opens at once", async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true });
    const items = () => app.count("role:menuitem");
    await app.rightClick("role:tree >> text:Pricing changes");
    expect(items()).toBe(3);
    await app.keyboard.press("escape");
    expect(items()).toBe(0);
    await app.rightClick("role:tree >> text:City transit");
    expect(app.count("role:menuitem[Delete…]")).toBe(1);
    // The next menu opens while this one is still open.
    await app.rightClick("role:tree >> text:Pricing changes");
    expect(app.count("role:menuitem[Delete…]")).toBe(1);
    await app.press("role:menuitem[Delete…]");
    expect(items()).toBe(0);
    await app.waitFor("role:alertdialog");
    await app.keyboard.press("escape");

    await app.press("id:sidebar-new-simulation");
    await app.press("id:setup-endpoint");
    expect(app.count("role:option") > 0).toBe(true);
    await app.keyboard.press("escape");
    expect(app.count("role:option") + app.count("role:listbox")).toBe(0);
  });
});

describe("the shared dialog", () => {
  const start = async (name: string): Promise<App> => {
    const app = await open("../Dialogs.tsx", { platform: "linux", width: 1000, height: 600 });
    await app.press(`role:button[Open ${name}]`);
    await app.waitFor(name === "destructive" || name === "cautious" ? "role:alertdialog" : "role:dialog");
    return app;
  };
  const log = (app: App) => app.texts().find((one) => one.startsWith("Log: "))!.slice(5);
  const after = async (app: App, ...keys: string[]) => {
    for (const key of keys) await app.keyboard.press(key);
    return log(app);
  };

  for (const [name, returned] of [
    ["plain", "acted"],
    ["alternative", "acted"],
    ["destructive", "closed"],
    ["cautious", "closed"],
    ["field", "submitted"],
    ["disabled", ""],
    ["sheet", "acted"],
  ] as const) {
    test(`${name}: Return leaves "${returned}", Escape closes`, async () => {
      const app = await start(name);
      expect(await after(app, "enter")).toBe(returned);
      if (returned !== "") {
        await app.waitFor("role:dialog", { state: "gone" });
        await app.waitFor("role:alertdialog", { state: "gone" });
        await app.press(`role:button[Open ${name}]`);
      }
      const logged = await after(app, "escape");
      expect(logged.split(", ").at(-1)).toBe("closed");
    });
  }

  test("its buttons are known by its id, whatever they say", async () => {
    for (const [which, says] of [
      ["alternative", "other"],
      ["cancel", "closed"],
      ["action", "acted"],
    ] as const) {
      const app = await start("alternative");
      await app.press(`id:alternative-${which}`);
      expect(log(app)).toBe(says);
    }
  });

  test("a button reached with Tab takes Return", async () => {
    // Tab goes round: from the action to the first button of the row.
    expect(await after(await start("alternative"), "tab", "enter")).toBe("other");
    expect(await after(await start("alternative"), "shift+tab", "enter")).toBe("closed");
    expect(await after(await start("destructive"), "tab", "enter")).toBe("acted");
  });

  test("Return runs an action that was not ready as the dialog opened, with nothing focused", async () => {
    const app = await start("late");
    expect(await after(app, "enter")).toBe("");
    await app.waitUntil(() => app.enabled("role:button[Go on]"));
    expect(await after(app, "enter")).toBe("acted");
  });

  test("a wide sheet stays in the window with its title and button in view", async () => {
    const app = await start("sheet");
    const sheet = app.layout("id:sheet")!;
    expect(sheet.width).toBe(758);
    expect(sheet.height <= 600 - 64).toBe(true);
    const done = app.layout("role:button[Done]")!;
    expect(done.y + done.height <= sheet.y + sheet.height).toBe(true);
    expect(app.shows("role:button[Cancel]")).toBe(false);
  });
});

test("a menu with checkable entries says which are on, and lines the others up with them", async () => {
  const app = await open("../Dialogs.tsx", { platform: "linux", width: 1000, height: 600 });
  await app.press("role:button[Show menu]");
  await app.waitFor("role:menuitemcheckbox[Compact]");
  expect(app.accessibility("role:menuitemcheckbox[Compact]")?.checked).toBe("true");
  expect(app.accessibility("role:menuitemcheckbox[Legend]")?.checked).toBe("false");
  const edge = (label: string) => app.layout(`text:${label}`)!.x;
  expect(edge("Legend")).toBe(edge("Compact"));
  expect(edge("Export…")).toBe(edge("Compact"));
  expect(edge("Size")).toBe(edge("Compact"));
  await app.press("role:menuitemcheckbox[Compact]");
  await app.press("role:button[Show menu]");
  await app.waitUntil(() => app.accessibility("role:menuitemcheckbox[Compact]")?.checked === "false");
});

/** Every dialog and sheet of the app: what Return and Escape do as it opens. */
describe("the app's dialogs", () => {
  const row = (name: string): string => `role:treeitem[${name}]`;
  const app = async (setting: Setting = {}): Promise<App> => {
    const opened = await openFake("../FakeApp.tsx", { endpoints: 1, library: true, ...setting });
    await opened.waitFor(row("Pricing changes"));
    await opened.press("label:Expand Pricing changes");
    await opened.press("label:Expand City transit");
    return opened;
  };
  const menu = async (on: App, name: string, item: string): Promise<void> => {
    // The menu before this one has the same entries.
    await on.waitUntil(() => on.count("role:menu") === 0);
    await on.rightClick(`role:tree >> text:${name}`);
    await choose(on, `role:menuitem[${item}]`);
  };
  /** Takes the sample's run for finished, as quitting asks about one that goes on. */
  const NO_RUN: Setting["ending"] = { at: 1, status: "completed" };
  const closed = (on: App): Promise<void> => on.waitUntil(() => !on.shows("role:dialog") && !on.shows("role:alertdialog"));
  const withQuestion = async (): Promise<App> => {
    const form = await app({ ending: NO_RUN });
    await form.press("id:sidebar-new-simulation");
    await form.type("id:setup-question", "Will members renew?");
    return form;
  };

  test("leaving the form: Return saves the draft, Escape stays", async () => {
    const form = await withQuestion();
    await form.press("role:button[Settings]");
    await form.waitFor("role:dialog");
    await form.keyboard.press("escape");
    await closed(form);
    expect(form.value("id:setup-question")).toBe("Will members renew?");
    await form.press("role:button[Settings]");
    await form.waitFor("role:dialog");
    await form.keyboard.press("enter");
    await form.waitFor("role:header[Settings]");
    await form.waitFor(row("Will members renew"));
  });

  test("closing the window: the same question, and Return saves before it closes", async () => {
    const form = await withQuestion();
    await form.window("main").pressClose();
    await form.waitFor("text:Save this setup as a draft?");
    await form.keyboard.press("escape");
    await closed(form);
    expect(form.window("main").state()).toBeTruthy();
    if (!headless(form)) return;
    await form.window("main").pressClose();
    await form.waitFor("text:Save this setup as a draft?");
    await form.keyboard.press("enter");
    await form.waitUntil(() => form.window("main").state() === null);
  });

  test("leaving the form: Tab reaches the button that throws the entries away", async () => {
    const form = await withQuestion();
    await form.press("role:button[Settings]");
    await form.waitFor("role:dialog");
    await form.keyboard.press("tab");
    await form.keyboard.press("enter");
    await form.waitFor("role:header[Settings]");
    expect(form.shows(row("Will members renew"))).toBe(false);
  });

  test("quitting: the same question, and Escape keeps the app open", async () => {
    if (onPlatform()) return;
    const form = await withQuestion();
    if (!headless(form)) return;
    await form.quitRequest();
    await form.waitFor("text:Save this setup as a draft?");
    await form.keyboard.press("escape");
    await closed(form);
    expect(form.quit()).toBe(false);
    await form.quitRequest();
    await form.waitFor("text:Save this setup as a draft?");
    await form.keyboard.press("enter");
    await form.waitUntil(() => form.quit());
  });

  test("closing the window asks nothing when nothing is unsaved", async () => {
    if (onPlatform()) return;
    // A run would be asked about.
    const plain = await app({ ending: NO_RUN });
    if (!headless(plain)) return;
    await plain.window("main").pressClose();
    expect(plain.window("main").state()).toBe(null);
  });

  test("discarding results: Return and Escape keep them", async () => {
    for (const key of ["enter", "escape"]) {
      const form = await app();
      await menu(form, "Night buses every 20 minutes", "Edit Setup");
      await form.waitFor("id:setup-question");
      await form.type("id:setup-question", " Every day?");
      await form.press("role:button[Save draft]");
      await form.waitFor("role:alertdialog");
      await form.keyboard.press(key);
      await closed(form);
      expect(form.count("label:/^Failed/")).toBe(1);
      // The key closed the dialog and no more: the page under it is still there, with what was typed.
      expect(form.value("id:setup-question")).toContain("Every day?");
    }
  });

  test("leaving a changed setup that has results: Return and Escape stay, as saving deletes them", async () => {
    const form = await app();
    await menu(form, "Night buses every 20 minutes", "Edit Setup");
    await form.type("id:setup-question", " Every day?");
    for (const key of ["enter", "escape"]) {
      await form.press("role:button[Settings]");
      await form.waitFor("role:alertdialog >> text:/^Saving deletes the results of the last run/");
      await form.keyboard.press(key);
      await closed(form);
      expect(form.value("id:setup-question")).toContain("Every day?");
      expect(form.count("label:/^Failed/")).toBe(1);
    }
    await form.press("role:button[Settings]");
    await form.press("role:alertdialog >> role:button[Delete and save]");
    await form.waitFor("role:header[Settings]");
    expect(form.count("label:/^Failed/")).toBe(0);
  });

  test("the endpoint sheet over a setup: Escape closes the sheet and leaves the setup", async () => {
    const form = await app({ endpoints: 0 });
    await menu(form, "Night buses every 20 minutes", "Edit Setup");
    await form.waitFor("id:setup-question");
    await form.press("id:setup-footer >> role:button[Add endpoint…]");
    await form.waitFor("role:dialog");
    await form.press("role:dialog >> role:button[Cancel]");
    await closed(form);
    await form.press("id:setup-footer >> role:button[Add endpoint…]");
    await form.waitFor("role:dialog");
    await form.keyboard.press("escape");
    await closed(form);
    expect(form.shows("id:setup-question")).toBe(true);
  });

  test("new space, rename space and rename simulation: Return does it, Escape does not", async () => {
    const on = await app();
    await on.press("label:New space");
    await on.type("id:name-field", "Harbour study");
    await on.keyboard.press("escape");
    await closed(on);
    expect(on.shows(row("Harbour study"))).toBe(false);
    await on.press("label:New space");
    await on.type("id:name-field", "Harbour study");
    await on.keyboard.press("enter");
    await on.waitFor(row("Harbour study"));
    await closed(on);

    await on.press("id:page-menu");
    await choose(on, "role:menuitem[Rename…]");
    await on.type("id:name-field", "Harbour study two");
    await on.keyboard.press("enter");
    await on.waitFor(row("Harbour study two"));

    await on.press(row("Remove the free tier"));
    await on.press("id:page-menu");
    await choose(on, "role:menuitem[Rename…]");
    await on.type("id:name-field", "Remove the free tier now");
    await on.keyboard.press("enter");
    await on.waitFor(row("Remove the free tier now"));
  });

  test("deleting a simulation, a space and an endpoint: Return and Escape delete nothing", async () => {
    const on = await app();
    for (const key of ["enter", "escape"]) {
      await menu(on, "Contactless fares only", "Delete…");
      await on.waitFor("role:alertdialog");
      await on.keyboard.press(key);
      await closed(on);
      await menu(on, "City transit", "Delete…");
      await on.waitFor("role:alertdialog");
      await on.keyboard.press(key);
      await closed(on);
      expect(on.shows(row("Contactless fares only"))).toBe(true);
    }
    await on.press("role:button[Settings]");
    for (const key of ["enter", "escape"]) {
      await on.press("role:button[Delete OpenAI]");
      await on.waitFor("role:alertdialog");
      await on.keyboard.press(key);
      await closed(on);
      expect(on.shows("role:group[OpenAI]")).toBe(true);
    }
  });

  test("running again: Return and Escape keep the results", async () => {
    const on = await app();
    await on.press(row("Contactless fares only"));
    for (const key of ["enter", "escape"]) {
      await on.keyboard.press("mod+r");
      // A paid run says what it takes, as the form does.
      await on.waitFor("role:alertdialog >> text:/^About 164–336 model calls and \\d+,000 tokens\\. Your service may charge for these\\.$/");
      await on.keyboard.press(key);
      await closed(on);
      expect(on.count("label:Stopped")).toBe(1);
    }
  });

  test("running again after a run that got no answer asks nothing", async () => {
    const usage = { calls: 24, failedCalls: 24, steps: 24, promptTokens: 0, completionTokens: 0, durationMs: 0 };
    const on = await app({ instead: { failed: { usage } } });
    await on.press(row("Night buses every 20 minutes"));
    await on.keyboard.press("mod+r");
    await on.waitUntil(() => on.count("label:Failed") === 0);
    expect(on.shows("role:alertdialog")).toBe(false);
  });

  test("stopping a run: Return and Escape keep it running", async () => {
    const on = await app();
    await on.press(row("Remove the free tier"));
    for (const key of ["enter", "escape"]) {
      await on.keyboard.press("mod+.");
      await on.waitFor("role:alertdialog >> text:Stop this run?");
      expect(on.shows("text:It cannot be continued. What was collected is kept.")).toBe(true);
      await on.keyboard.press(key);
      await closed(on);
      expect(on.count("label:Stopped")).toBe(1);
    }
    await on.keyboard.press("mod+.");
    await on.press("id:stop-run-action");
    await on.waitUntil(() => on.count("label:Stopped") === 2);
  });

  test("a run whose end is not saved yet cannot be stopped", async () => {
    const on = await app({ instead: { running: { endUnsaved: true, error: "The disk is full." } } });
    await on.press(row("Remove the free tier"));
    await on.keyboard.press("mod+.");
    expect(on.count("role:alertdialog")).toBe(0);
  });

  test("the endpoint sheet: Return in a field saves, Escape closes", async () => {
    const on = await app({ endpoints: 0 });
    await on.press("role:button[Settings]");
    await on.press("role:button[Add endpoint…]");
    await on.press("id:endpoint-preset");
    await choose(on, "role:option[Anthropic]");
    await on.type("id:endpoint-key", "not-a-real-key");
    await on.keyboard.press("enter");
    await on.waitFor("role:group[Anthropic]");
    await closed(on);
    await on.press("role:button[Edit]");
    await on.waitFor("role:dialog");
    await on.keyboard.press("escape");
    await closed(on);
  });

  test("the search: Return opens the first result, Escape closes", async () => {
    const on = await app();
    await on.keyboard.press("mod+k");
    await on.type("id:search-field", "contactless");
    await on.keyboard.press("escape");
    await closed(on);
    await on.keyboard.press("mod+k");
    await on.type("id:search-field", "contactless");
    await on.keyboard.press("enter");
    await on.waitFor("role:header[Contactless fares only]");
  });
});
