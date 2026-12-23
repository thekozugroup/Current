import { describe, expect, test, type App } from "nsh/test";
import { UNPRICED, UNRUNNABLE } from "../fake-core";
import type { Setting } from "../FakeApp";
import { openFake } from "../open-fake";
import { fillScenario, typeInto } from "./fill";

const QUESTION = "What do you want to find out?";

async function newForm(setting: Setting = {}): Promise<App> {
  const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true, ...setting });
  await app.waitFor("role:treeitem[Pricing changes]");
  await app.press("id:sidebar-new-simulation");
  await app.waitFor("text:/model calls/");
  return app;
}

/** Opens the setup of a simulation of City transit from its row's menu. */
async function editSetup(name: string, item = "Edit Setup"): Promise<App> {
  const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true });
  await app.press("label:Expand City transit");
  await app.press("label:Expand Pricing changes");
  await app.rightClick(`role:tree >> text:${name}`);
  await app.press(`role:menuitem[${item}]`);
  return app;
}

const row = (name: string): string => `role:treeitem[${name}]`;

describe("a new simulation", () => {
  test("runs with nothing but a question and shows its page", async () => {
    const app = await newForm();
    expect(app.value("id:setup-size")).toBe("24");
    expect(app.value("id:setup-rounds")).toBe("6");
    await typeInto(app, QUESTION, "Will members renew if the fee goes up?");
    await app.press("id:setup-run");
    await app.waitFor("role:header[Will members renew if the fee goes up]");
    expect(app.accessibility("role:tab[Overview]")?.selected).toBe(true);
    expect(app.count("label:Round 0 of 6")).toBe(1);
  });

  test("keeps everything that was entered as a draft", async () => {
    const app = await newForm();
    await fillScenario(app);
    await app.press("role:button[Save draft]");
    await app.waitFor(row("Library closes on Mondays"));
    await app.press(row("City transit"));
    await app.press(row("Library closes on Mondays"));
    await app.waitFor("label:Value of Late opening");
    expect(app.value("label:Value of Late opening")).toBe("Thursday until 9 pm");
    expect(app.value("label:Note on Late opening")).toBe("Asked for in last year's survey");
    expect(app.value("label:Name of segment 2")).toBe("Retired regulars");
    expect(app.value("label:Option 3")).toBe("Stop going");
    expect(app.value("label:What happens in event 1")).toContain("visitor numbers");
    expect(app.shows("role:button[Leave without saving]")).toBe(false);
  });

  test("says what is missing where it is missing, until it is there", async () => {
    const app = await newForm();
    await typeInto(app, "Name of factor 1", "Annual fee");
    await app.press("role:button[Add outcome]");
    await app.press("id:setup-run");
    await app.waitFor("text:4 fields need your attention");
    expect(app.shows("text:Write the question you want answered.")).toBe(true);
    expect(app.shows("text:Enter a value for this factor or remove it.")).toBe(true);
    await typeInto(app, "Value of Annual fee", "$55");
    await app.waitFor("text:3 fields need your attention");
    await app.press("label:Remove outcome 1");
    await app.waitFor("text:Write the question for this outcome or remove it.", { state: "gone" });
    await typeInto(app, QUESTION, "Will members renew?");
    await app.waitFor("text:/model calls/");
    // The press on Run that failed left no draft behind.
    await app.press("label:Expand City transit");
    await app.press("label:Expand Pricing changes");
    expect(app.count("label:Not run yet")).toBe(1);
  });

  test("checks numbers as they are typed", async () => {
    const app = await newForm();
    const before = app.texts().find((text) => text.includes("model calls"));
    await app.clear("id:setup-rounds");
    await app.type("id:setup-rounds", "0");
    await app.waitUntil(() => app.texts().some((text) => text.includes("model calls") && text !== before));
    expect(app.shows("role:button[Add event]")).toBe(false);
  });

  test("shows the problem that only the core knows, and saves over the first attempt", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, UNRUNNABLE);
    await app.press("id:setup-run");
    await app.waitFor("text:The endpoint for this simulation was deleted. Choose another one.");
    await app.clear(`label:${QUESTION}`);
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("id:setup-run");
    await app.waitFor("role:tab[Overview]");
    expect(app.count(row(UNRUNNABLE))).toBe(0);
    expect(app.count(row("Will members renew"))).toBe(1);
  });

  test("makes a space of its own on a first run", async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1 });
    await app.press("role:button[New simulation] >> nth=0");
    await app.waitFor("id:setup-new-space");
    expect(app.value("id:setup-new-space")).toBe("My simulations");
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Save draft]");
    await app.waitFor(row("My simulations"));
    await app.waitFor(row("Will members renew"));
  });

  test("starts in the space whose plus was pressed", async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true });
    await app.hover(row("Pricing changes"));
    await app.press("label:New simulation in Pricing changes");
    await app.waitFor("id:setup-space");
    expect(app.shows("id:setup-space >> text:Pricing changes")).toBe(true);
  });
});

describe("people", () => {
  test("suggests segments once there is a question, and can bring the old ones back", async () => {
    const app = await newForm();
    expect(app.enabled("role:button[Suggest segments]")).toBe(false);
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Neighbours");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("label:Name of segment 3");
    expect(app.value("label:Name of segment 1")).toBe("Long-time members");
    await app.press("role:button[Bring mine back]");
    await app.waitFor("label:Name of segment 3", { state: "gone" });
    expect(app.value("label:Name of segment 1")).toBe("Neighbours");
  });

  test("wants shares of 100 to run, not to save", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Neighbours");
    await app.clear("label:Share of Neighbours in percent");
    await app.type("label:Share of Neighbours in percent", "40");
    await app.waitFor("text:Shares add up to 40%");
    await app.press("id:setup-run");
    await app.waitFor("text:/40% in total/");
    await app.press("role:button[Split evenly]");
    await app.waitFor("text:Shares add up to 100%");
    await app.press("id:setup-run");
    await app.waitFor("role:tab[Overview]");
  });

  test("shows the core's warnings about small groups", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("label:Name of segment 3");
    await app.clear("id:setup-size");
    await app.type("id:setup-size", "6");
    await app.waitFor("text:/gets 2 people/");
    expect(app.count("text:/gets 2 people/")).toBe(3);
    expect(app.shows("text:/^and .* more$/")).toBe(false);
  });

  test("shows three warnings at most, and one where the window is short", async () => {
    for (const [height, shown] of [[780, 3], [560, 1]] as const) {
      const app = await newForm({ size: { width: 880, height } });
      await app.clear("id:setup-size");
      await app.type("id:setup-size", "5");
      for (let i = 0; i < 5; i++) await app.press("role:button[Add segment]");
      await app.waitFor(`text:and ${5 - shown} more`);
      expect(app.count("text:/gets 1 person/")).toBe(shown);
      if (height === 560) expect(app.layout("id:setup-footer")!.height).toBeLessThan(98);
    }
  });
});

describe("taking something out", () => {
  test("can be undone until the list changes again, when it held text", async () => {
    const app = await newForm();
    await app.press("role:button[Add outcome]");
    await app.press("role:button[Add outcome]");
    // Nothing is written in this one.
    await app.press("label:Remove outcome 1");
    expect(app.shows("text:/removed\\.$/")).toBe(false);
    await typeInto(app, "Question to ask", "Will you renew?");
    await typeInto(app, "Option 1", "Yes");
    await app.press("role:button[Add outcome]");
    await app.press("label:Remove outcome 1");
    expect(app.shows("text:Outcome 1 removed.")).toBe(true);
    await app.press("role:button[Undo]");
    expect(app.shows("text:Outcome 1 removed.")).toBe(false);
    expect(app.value("label:Question to ask >> nth=0")).toBe("Will you renew?");
    expect(app.value("label:Option 1 >> nth=0")).toBe("Yes");
    await app.press("label:Remove outcome 1");
    await typeInto(app, "Question to ask", "Another");
    expect(app.shows("role:button[Undo]")).toBe(false);
  });

  test("brings back a segment with the shares there were", async () => {
    const app = await newForm();
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Members");
    await app.press("role:button[Add segment]");
    await app.press("label:Remove Members");
    expect(app.value("label:Share of segment 1 in percent")).toBe("100");
    await app.press("role:button[Undo]");
    expect(app.value("label:Share of Members in percent")).toBe("50");
    expect(app.value("label:Share of segment 2 in percent")).toBe("50");
  });

  test("brings back a note", async () => {
    const app = await newForm();
    await typeInto(app, "Name of factor 1", "Fee");
    await app.press("role:button[Add note to Fee]");
    await typeInto(app, "Note on Fee", "Set by the board");
    await app.press("label:Remove note of Fee");
    expect(app.shows("role:button[Add note to Fee]")).toBe(true);
    await app.press("role:button[Undo]");
    expect(app.value("label:Note on Fee")).toBe("Set by the board");
  });
});

describe("the page", () => {
  test("draws a line under the title bar once it is scrolled", async () => {
    const app = await newForm();
    expect(app.shows("id:scroll-edge")).toBe(false);
    await app.scroll("id:setup-question", 120);
    await app.waitFor("id:scroll-edge");
    await app.scroll("id:setup-question", -120);
    await app.waitFor("id:scroll-edge", { state: "gone" });
  });
});

describe("problems", () => {
  test("give the first input the keyboard focus, and the count goes back to it", async () => {
    const app = await newForm();
    await app.press("role:button[Add outcome]");
    await app.press("id:setup-run");
    await app.waitFor("text:3 fields need your attention");
    expect(app.accessibility("id:setup-question")?.description).toBe("Write the question you want answered.");
    await app.wait(50);
    await app.keyboard.press("a");
    expect(app.value("id:setup-question")).toBe("a");
    await app.waitFor("text:2 fields need your attention");
    await app.press("id:setup-problems");
    await app.wait(50);
    await app.keyboard.press("b");
    expect(app.value("label:Question to ask")).toBe("b");
  });

  test("open Advanced while it hides one", async () => {
    const app = await newForm();
    await app.press("role:button[Advanced]");
    await app.clear("label:Temperature");
    await app.type("label:Temperature", "1.5");
    await app.press("role:button[Advanced]");
    await app.waitFor("text:1 field needs your attention");
    await app.waitFor("text:This endpoint takes a temperature of 1 at most.");
  });

  test("an estimate that fails says so and does not stand in the way", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, UNPRICED);
    await app.waitFor("text:The estimate is not available. You can still run.");
    await app.press("id:setup-run");
    await app.waitFor("role:tab[Overview]");
  });
});

describe("the model", () => {
  test("is the endpoint's default one, and can be typed", async () => {
    const app = await newForm();
    expect(app.value("id:setup-model-input")).toBe("gpt-5-mini");
    await app.clear("id:setup-model-input");
    await app.type("id:setup-model-input", "house-model");
    await app.press("text:Use “house-model”");
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Save draft]");
    await app.waitFor(row("Will members renew"));
    await app.waitFor("id:setup-model-input");
    expect(app.value("id:setup-model-input")).toBe("house-model");
  });

  test("without an endpoint, adds one from the form and uses it", async () => {
    const app = await newForm({ endpoints: 0 });
    expect(app.shows("text:No endpoints yet. Add one to run a simulation.")).toBe(true);
    await typeInto(app, QUESTION, "Will members renew?");
    expect(app.texts()).toContain("Add an endpoint to run this.");
    expect(app.shows("text:To get suggestions, add an endpoint.")).toBe(true);
    await app.press("id:setup-footer >> role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await app.press("role:option[Ollama]");
    await app.press("role:button[Fetch models]");
    await app.waitFor("text:/models found/");
    await app.press("id:endpoint-model");
    await app.press("role:option[llama3.3]");
    await app.press("id:endpoint-save");
    await app.waitFor("id:setup-endpoint");
    expect(app.shows("id:setup-endpoint >> text:Ollama")).toBe(true);
    expect(app.value("id:setup-model-input")).toBe("llama3.3");
    expect(app.value(`label:${QUESTION}`)).toBe("Will members renew?");
  });
});

describe("leaving with unsaved changes", () => {
  test("asks, and stays, leaves or saves", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press(row("City transit"));
    await app.press("role:dialog >> role:button[Cancel]");
    expect(app.value(`label:${QUESTION}`)).toBe("Will members renew?");
    await app.press("role:button[Settings]");
    await app.press("role:button[Leave without saving]");
    await app.waitFor("role:header[Settings]");
    expect(app.count(row("Will members renew"))).toBe(0);

    await app.press("id:sidebar-new-simulation");
    await typeInto(app, QUESTION, "Will members leave?");
    await app.press("role:button[Settings]");
    await app.press("role:dialog >> role:button[Save draft]");
    await app.waitFor("role:header[Settings]");
    await app.press("label:Expand Pricing changes");
    expect(app.shows(row("Will members leave"))).toBe(true);
  });

  test("does not ask when nothing changed", async () => {
    const app = await newForm();
    await app.press("role:button[Settings]");
    expect(app.shows("role:header[Settings]")).toBe(true);
  });
});

describe("a simulation that has run", () => {
  test("shows a complete one to read, and copies it to change", async () => {
    const app = await editSetup("Raise the monthly plan to $49", "Show Setup");
    await app.waitFor("role:button[Duplicate to change]");
    expect(app.shows("text:$49, up from $39")).toBe(true);
    expect(app.shows("id:setup-run")).toBe(false);
    await app.press("role:button[Duplicate to change]");
    await app.waitFor(row("Raise the monthly plan to $49 copy"));
    await app.waitFor("label:Value of Monthly price");
    expect(app.value("label:Value of Monthly price")).toBe("$49, up from $39");
  });

  test("asks before a failed one loses its results", async () => {
    const app = await editSetup("Night buses every 20 minutes");
    await app.waitFor(`label:${QUESTION}`);
    await typeInto(app, QUESTION, " Every day?");
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Delete the earlier results?");
    await app.press("role:button[Cancel]");
    expect(app.count("label:/^Failed/")).toBe(1);
    await app.press("role:button[Save draft]");
    await app.press("role:button[Delete and save]");
    await app.waitFor("label:/^Failed/", { state: "gone" });
  });

  test("a new name alone deletes nothing", async () => {
    const app = await editSetup("Contactless fares only");
    await app.waitFor("id:setup-name");
    await app.type("id:setup-name", " again");
    await app.press("role:button[Save draft]");
    await app.waitFor(row("Contactless fares only again"));
    expect(app.count("label:Stopped")).toBe(1);
  });
});
