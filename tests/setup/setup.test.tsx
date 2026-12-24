import { describe, expect, test, type App } from "nsh/test";
import { WHICH_MODEL } from "../../src/endpoints/words";
import { AGENT_QUESTION, CONTESTED, FINISHED_ELSEWHERE, OPEN_LIST, RACED, REMOTE, RUN_ELSEWHERE, RUNNING_ELSEWHERE, UNPRICED, UNRUNNABLE } from "../fake-core";
import type { Setting } from "../FakeApp";
import { choose, openFake, popupsGone } from "../open-fake";
import { still } from "../shoot";
import { fillScenario, refused, typeInto } from "./fill";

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
  await choose(app, `role:menuitem[${item}]`);
  return app;
}

/** Whether a field is drawn as the one with the keyboard focus, which only one can be. */
const inFocus = (app: App, field: string): boolean => {
  const [edge, ...others] = [field, `label:${QUESTION}`, "id:setup-name"].map((one) => app.viewStyle(one)?.borderColors?.[0]);
  return edge !== undefined && !others.includes(edge);
};

/** Holds that the page of a form has the focus: the next stop is its first field, the space. */
async function onFirstField(app: App): Promise<void> {
  await still(app);
  await app.keyboard.press("tab");
  await still(app);
  await app.keyboard.press("enter");
  await app.waitFor("role:option[City transit]");
  await app.keyboard.press("escape");
  await popupsGone(app);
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
    expect(app.value("label:Note on Late opening")).toBe("Asked for in last year’s survey");
    expect(app.value("label:Name of segment 2")).toBe("Retired regulars");
    expect(app.value("label:Option 3 of outcome 1")).toBe("Stop going");
    expect(app.value("label:What happens in event 1")).toContain("visitor numbers");
    expect(app.shows("role:button[Leave without saving]")).toBe(false);
  }, 120_000);

  test("says what is missing where it is missing, until it is there", async () => {
    const app = await newForm();
    await app.press("role:button[Add factor]");
    await typeInto(app, "Name of factor 1", "Annual fee");
    await app.press("role:button[Add outcome]");
    await app.press("id:setup-run");
    await refused(app, "text:4 fields need your attention");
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
    expect(app.shows("text:Everyone answers once, with no discussion.")).toBe(true);
  });

  test("shows an endpoint that cannot be used at the Endpoint field, and creates no draft", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, UNRUNNABLE);
    await app.press("id:setup-run");
    await refused(app, "text:The endpoint for this simulation was deleted. Choose another one.");
    expect(app.accessibility("id:setup-endpoint")?.description).toBe(
      "The endpoint for this simulation was deleted. Choose another one.",
    );
    await app.press("label:Expand Pricing changes");
    expect(app.count(row(UNRUNNABLE))).toBe(0);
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
    const reason = "text:Write the question first.";
    expect(app.shows(reason)).toBe(false);
    await app.press("role:button[Suggest segments]");
    await app.waitFor(reason);
    // The button may be out of view by now, so the field says why it is on screen.
    const why = "text:Needed to suggest segments.";
    expect(app.shows(why)).toBe(true);
    // The question has the focus, so it takes what is typed next.
    await still(app);
    await app.keyboard.press("w");
    expect(app.value("id:setup-question")).toBe("w");
    await app.clear("id:setup-question");
    await typeInto(app, QUESTION, "Will members renew?");
    expect(app.shows(reason) || app.shows(why)).toBe(false);
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Neighbours");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("label:Name of segment 3");
    expect(app.value("label:Name of segment 1")).toBe("Long-time members");
    expect(app.shows("text:Your segments were replaced.")).toBe(true);
    await app.press("role:button[Undo]");
    await app.waitFor("label:Name of segment 3", { state: "gone" });
    expect(app.value("label:Name of segment 1")).toBe("Neighbours");
  });

  test("wants at least one share above 0 to run, and names of their own", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Neighbours");
    await app.clear("label:Share of Neighbours in percent");
    await app.type("label:Share of Neighbours in percent", "0");
    await app.press("id:setup-run");
    await refused(app, "text:0% in total. Give at least one segment a share above 0.");
    await app.clear("label:Share of Neighbours in percent");
    await app.type("label:Share of Neighbours in percent", "40");
    await app.waitFor("text:Shares add up to 40%. People are divided in proportion.");
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 2", "neighbours");
    await app.press("id:setup-run");
    await refused(app, "text:Give each segment a different name.");
    await app.type("label:Name of segment 2", "Visitors");
    await app.press("id:setup-run");
    await app.waitFor("role:tab[Overview]");
  });

  test("shows the core's one warning about small groups, whatever their number", async () => {
    const app = await newForm({ size: { width: 880, height: 560 } });
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Members");
    await app.press("role:button[Add segment]");
    const share = async (segment: string, percent: string): Promise<void> => {
      await app.clear(`label:Share of ${segment} in percent`);
      await app.type(`label:Share of ${segment} in percent`, percent);
    };
    const low = (): boolean => app.layout("id:setup-footer")!.height < 98;
    await share("Members", "4");
    await share("segment 2", "96");
    await app.waitFor("text:/^“Members” gets 1 person, which says very little\\. Raise its share or add people\\.$/");
    expect(low()).toBe(true);
    await app.clear("id:setup-size");
    await app.type("id:setup-size", "4");
    await share("Members", "50");
    await share("segment 2", "50");
    await app.waitFor("text:/^2 segments get fewer than 3 people each/");
    expect(low()).toBe(true);
    for (let i = 0; i < 10; i++) await app.press("role:button[Add segment]");
    await app.waitFor("text:/^12 segments get fewer than 3 people each/");
    expect(low()).toBe(true);
    expect(app.shows("text:/^and .* more$/")).toBe(false);
  }, 120_000);

  test("shows three warnings at most, and one where the window is short", async () => {
    for (const [height, shown] of [[780, 3], [560, 1]] as const) {
      const app = await newForm({ size: { width: 880, height } });
      await typeInto(app, QUESTION, "Will members renew?");
      await typeInto(app, "Statement (optional)", "Paying $55 on May 1 for 12 months is fair.");
      const values = [["Fee", "$55"], ["Date", "May 1"], ["Term", "12 months"]] as const;
      for (const [index, [name, value]] of values.entries()) {
        await app.press("role:button[Add factor]");
        await typeInto(app, `Name of factor ${index + 1}`, name);
        await typeInto(app, `Value of ${name}`, value);
      }
      await app.clear("id:setup-size");
      await app.type("id:setup-size", "4");
      await app.press("role:button[Add segment]");
      await app.press("role:button[Add segment]");
      await app.press("role:button[Save draft]");
      await app.waitFor(row("Will members renew"));
      await app.waitFor("label:Value of Fee");
      for (const [name] of values) {
        await app.clear(`label:Value of ${name}`);
        await typeInto(app, `Value of ${name}`, "Another");
      }
      await app.waitFor(`text:and ${4 - shown} more`);
      expect(app.count("text:/^Your statement mentions/")).toBe(shown - 1);
      if (height === 560) expect(app.layout("id:setup-footer")!.height).toBeLessThan(98);
    }
  }, 120_000);

  test("offers suggestions that come after more was written, and replaces nothing by itself", async () => {
    const app = await newForm({ delays: { "population/suggest": 4_000 } });
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Add segment]");
    const ask = async (name: string): Promise<void> => {
      await app.press("role:button[Suggest segments]");
      await app.clear("label:Name of segment 1");
      await typeInto(app, "Name of segment 1", name);
      await app.waitFor("text:The suggested segments are ready.", { timeout: 20_000 });
      expect(app.value("label:Name of segment 1")).toBe(name);
      expect(app.shows("label:Name of segment 2")).toBe(false);
    };
    await ask("Neighbours");
    // The focus was elsewhere last, as a control that goes may hand it back.
    await app.type("id:setup-name", "Renewal");
    await app.press("role:button[Keep mine]");
    expect(app.shows("text:The suggested segments are ready.")).toBe(false);
    expect(app.value("label:Name of segment 1")).toBe("Neighbours");
    // Each of these buttons goes as it is pressed, and leaves the keyboard focus on what it was about.
    await still(app);
    expect(inFocus(app, "label:Name of segment 1")).toBe(true);
    await ask("Regulars");
    await app.press("role:button[Use suggestions]");
    await app.waitFor("label:Name of segment 3");
    expect(app.value("label:Name of segment 1")).toBe("Long-time members");
    await still(app);
    // What the suggestions replaced is what was there then, not what was there when they were asked for.
    await app.keyboard.press("enter");
    await app.waitFor("label:Name of segment 3", { state: "gone" });
    expect(app.value("label:Name of segment 1")).toBe("Regulars");
    // The row added last takes the focus whenever it appears. That is another one from here on.
    await app.press("role:button[Add factor]");
    await ask("Members");
    await app.press("role:button[Use suggestions]");
    await app.type("id:setup-name", "s");
    await app.press("role:button[Undo]");
    await app.waitFor("label:Name of segment 3", { state: "gone" });
    await still(app);
    expect(inFocus(app, "label:Name of segment 1")).toBe(true);
  }, 120_000);

  test("shows a failed suggestion with the endpoint's own words under it", async () => {
    const app = await newForm({ endpoints: 3 });
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Office server]");
    await app.type("id:setup-model-input", "house");
    await choose(app, "text:Use “house”");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("text:The endpoint rejected the API key (401). Under Model, choose Edit… to check the key.");
    expect(app.count(`text:The endpoint answered: “${REMOTE}”`)).toBe(1);
    await app.press("role:button[Fetch models]");
    await app.waitUntil(() => app.count(`text:The endpoint answered: “${REMOTE}”`) === 2);
    // The endpoint is changed from here, so neither sends anyone to Settings.
    expect(app.shows("text:/in Settings/")).toBe(false);
  });
});

describe("what shows only when it applies", () => {
  test("a new form has no factor, and Add factor opens the first and takes the focus", async () => {
    const app = await newForm();
    expect(app.shows("label:Name of factor 1")).toBe(false);
    await app.press("role:button[Add factor]");
    await app.waitFor("label:Name of factor 1");
    await app.keyboard.press("f");
    expect(app.value("label:Name of factor 1")).toBe("f");
  });

  test("splitting evenly is offered for shares that are not even, and the total where it is wrong", async () => {
    const app = await newForm();
    const split = "role:button[Split evenly]";
    const share = async (percent: string): Promise<void> => {
      await app.clear("label:Share of segment 1 in percent");
      await app.type("label:Share of segment 1 in percent", percent);
    };
    await app.press("role:button[Add segment]");
    await share("40");
    expect(app.shows("text:/^Shares add up to 40%/")).toBe(true);
    expect(app.shows(split)).toBe(false);
    await share("100");
    expect(app.shows("text:/^Shares add up/")).toBe(false);
    await app.press("role:button[Add segment]");
    expect(app.shows(split)).toBe(false);
    await share("70");
    expect(app.shows("text:/^Shares add up to 120%/")).toBe(true);
    await app.press(split);
    expect(app.shows("text:/^Shares add up/")).toBe(false);
    expect(app.shows(split)).toBe(false);
    // The button is gone, so the first share has the keyboard focus.
    await still(app);
    await app.keyboard.press("up");
    await app.waitUntil(() => app.value("label:Share of segment 1 in percent") === "51");
  });

  test("a number out of range is held to it, and the range says why until the next number", async () => {
    const app = await newForm();
    const usual = "text:More people give steadier numbers and take more model calls.";
    expect(app.shows(usual)).toBe(true);
    await app.clear("id:setup-size");
    await app.type("id:setup-size", "500");
    await app.keyboard.press("tab");
    await app.waitFor("text:4 to 200");
    expect(app.value("id:setup-size")).toBe("200");
    expect(app.accessibility("id:setup-size")?.description).toBe("4 to 200");
    await app.clear("id:setup-size");
    await app.type("id:setup-size", "30");
    await app.waitFor(usual);
    expect(app.shows("text:4 to 200")).toBe(false);
  });

  test("a helper line that is not shown is still there for a screen reader", async () => {
    const app = await newForm();
    expect(app.shows("text:Keeps related simulations together.")).toBe(false);
    expect(app.accessibility("id:setup-space")?.description).toBe("Keeps related simulations together.");
  });
});

describe("taking something out", () => {
  test("can be undone until the list changes again, when it held text", async () => {
    const app = await newForm();
    await app.press("role:button[Add outcome]");
    await app.press("role:button[Add outcome]");
    // The page slides to the new row by most of its height. A press meanwhile lands where its button was.
    await still(app);
    // Nothing is written in this one.
    await app.press("label:Remove outcome 1");
    await app.waitFor("label:Remove outcome 2", { state: "gone" });
    await still(app);
    expect(app.shows("text:/removed\\.$/")).toBe(false);
    await typeInto(app, "Question to ask in outcome 1", "Will you renew?");
    await typeInto(app, "Option 1 of outcome 1", "Yes");
    await app.press("role:button[Add outcome]");
    await app.waitFor("label:Remove outcome 2");
    await still(app);
    await app.press("label:Remove outcome 1");
    await app.waitFor("text:Outcome 1 removed.");
    await still(app);
    await app.press("role:button[Undo]");
    await app.waitFor("text:Outcome 1 removed.", { state: "gone" });
    await still(app);
    expect(app.value("label:Question to ask in outcome 1")).toBe("Will you renew?");
    expect(app.value("label:Option 1 of outcome 1")).toBe("Yes");
    await app.press("label:Remove outcome 1");
    await app.waitFor("role:button[Undo]");
    await still(app);
    await typeInto(app, "Question to ask in outcome 1", "Another");
    await app.waitFor("role:button[Undo]", { state: "gone" });
  });

  test("brings back a segment with the shares there were", async () => {
    const app = await newForm();
    await app.press("role:button[Add segment]");
    await typeInto(app, "Name of segment 1", "Members");
    await app.press("role:button[Add segment]");
    await still(app);
    await app.press("label:Remove Members");
    expect(app.value("label:Share of segment 1 in percent")).toBe("100");
    await app.press("role:button[Undo]");
    expect(app.value("label:Share of Members in percent")).toBe("50");
    expect(app.value("label:Share of segment 2 in percent")).toBe("50");
  });

  test("brings back a note", async () => {
    const app = await newForm();
    await app.press("role:button[Add factor]");
    await typeInto(app, "Name of factor 1", "Fee");
    // A note says why a factor has its value, so it waits for one.
    expect(app.shows("role:button[Add note to Fee]")).toBe(false);
    await typeInto(app, "Value of Fee", "$55");
    await app.press("role:button[Add note to Fee]");
    await typeInto(app, "Note on Fee", "Set by the board");
    await app.press("label:Remove note of Fee");
    expect(app.shows("role:button[Add note to Fee]")).toBe(true);
    await app.press("role:button[Undo]");
    expect(app.value("label:Note on Fee")).toBe("Set by the board");
  });
});

describe("the keyboard focus", () => {
  test("starts at the question of a new simulation, and at nothing of a saved one", async () => {
    const app = await newForm();
    await app.keyboard.press("w");
    expect(app.value("id:setup-question")).toBe("w");
    const saved = await editSetup("Annual billing by default", "Open");
    await saved.waitFor("id:setup-question");
    const question = saved.value("id:setup-question");
    await saved.keyboard.press("w");
    expect(saved.value("id:setup-question")).toBe(question);
  });

  test("goes from a row that is taken out to Undo, from there to the row, and from an empty one to its neighbour", async () => {
    const app = await newForm();
    await app.press("role:button[Add factor]");
    await typeInto(app, "Name of factor 1", "Fee");
    await app.press("role:button[Add factor]");
    await app.press("label:Remove Fee");
    await app.waitFor("text:Factor 1 removed.");
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("label:Name of factor 2");
    await still(app);
    await app.keyboard.press("s");
    expect(app.value("label:Name of factor 1")).toContain("s");
    // The second one is empty.
    await app.press("label:Remove factor 2");
    await still(app);
    await app.keyboard.press("x");
    expect(app.value("label:Name of factor 1")).toContain("x");
  });

  test("goes to the button that adds a row when the last one is taken out", async () => {
    const app = await newForm();
    await app.press("role:button[Add segment]");
    await still(app);
    await app.press("label:Remove segment 1");
    await app.waitFor("label:Name of segment 1", { state: "gone" });
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("label:Name of segment 1");
  });

  /** Leaves the form by `button`, and presses the first control of what `shown` is on, by key. */
  const goOn = async (app: App, button: string, shown: string): Promise<void> => {
    await app.press(button);
    await app.waitFor(shown);
    await still(app);
    await app.keyboard.press("tab");
    await still(app);
    await app.keyboard.press("enter");
  };
  /** How often the results were read. These fakes have none, so the first control of their page reads them again. */
  const reads = (app: App): number =>
    (JSON.parse(app.storage()["test.asked"] ?? "{}") as Record<string, number>)["simulations/results"] ?? 0;
  const READ_AGAIN = "role:button[Try again]";
  const runAndReadAgain = async (app: App): Promise<void> => {
    await goOn(app, "id:setup-run", READ_AGAIN);
    const before = reads(app);
    await app.keyboard.press("enter");
    await app.waitUntil(() => reads(app) > before);
  };

  test("goes from Run to the page of the run", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await runAndReadAgain(app);
  });

  test("goes from the first save to the page of the draft, and from Run there to the results", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await goOn(app, "role:button[Save draft]", "text:Will members renew");
    // The first control there is the space.
    await app.waitFor("role:option[City transit]");
    await app.keyboard.press("escape");
    await app.waitFor("role:option[City transit]", { state: "gone" });
    await runAndReadAgain(app);
  });

  /** Adds an endpoint in the open sheet and waits until that is gone. */
  const addOllama = async (app: App): Promise<void> => {
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Ollama (on this computer)]");
    await app.press("id:endpoint-save");
    await app.waitFor("role:dialog", { state: "gone" });
    await still(app);
  };

  test("goes to the choice of an endpoint from either button that added the first", async () => {
    for (const button of ["id:setup-footer >> role:button[Add endpoint…]", "id:setup-form >> role:button[Add endpoint…]"]) {
      const app = await newForm({ endpoints: 0 });
      await app.press(button);
      await addOllama(app);
      await app.keyboard.press("enter");
      await app.waitFor("role:option[Ollama]");
    }
  });

  test("goes to the question of a new simulation from wherever it was asked for", async () => {
    const typed = async (app: App): Promise<void> => {
      await app.waitFor("id:setup-question");
      await still(app);
      await app.keyboard.press("w");
      await app.waitUntil(() => app.value("id:setup-question") === "w");
    };
    for (const library of [false, true]) {
      const app = await openFake("../FakeApp.tsx", { endpoints: 1, library });
      await app.press("role:region >> role:button[New simulation]");
      await typed(app);
    }
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true });
    await app.press("role:treeitem[City transit]");
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[New Simulation]");
    await typed(app);
    const other = await openFake("../FakeApp.tsx", { endpoints: 1, library: true });
    await other.press("role:button[Settings]");
    await other.press("role:tab[General]");
    await still(other);
    await other.keyboard.press("mod+n");
    await typed(other);
  }, 60_000);

  test("goes to “New simulation” from the button of the first screen that added the first endpoint", async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 0 });
    await app.press("role:button[Add endpoint…]");
    await addOllama(app);
    await app.keyboard.press("enter");
    await app.waitFor("id:setup-question");
  });

  test("goes to the sample from the button that loads it", async () => {
    for (const from of ["home", "settings"]) {
      const app = await openFake("../FakeApp.tsx", { endpoints: 0 });
      if (from === "settings") {
        await app.press("role:button[Settings]");
        await app.press("role:tab[General]");
      }
      await app.press("role:button[Load sample space]");
      await app.waitFor("role:header[Raise the monthly plan to $49]");
      await still(app);
      await app.keyboard.press("shift+tab");
      await still(app);
      await app.keyboard.press("enter");
      await app.waitFor("role:menuitem[Rename…]");
    }
  });

  test("goes from a deleted space to the first screen", async () => {
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 });
    await app.press("role:treeitem[City transit]");
    await app.waitFor("role:header[City transit]");
    await app.press("id:page-menu");
    await app.press("role:menuitem[Delete…]");
    await app.press("role:button[Delete space]");
    await app.waitFor("text:No simulation selected");
    await still(app);
    await app.keyboard.press("tab");
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("id:setup-question");
  });

  test("stays among the options when one is taken out", async () => {
    const app = await newForm();
    await app.press("role:button[Add outcome]");
    await still(app);
    await app.press("role:button[Add option to outcome 1]");
    await still(app);
    await app.press("label:Remove option 2 of outcome 1");
    await still(app);
    await app.keyboard.press("n");
    expect(app.value("label:Option 2 of outcome 1")).toBe("n");
  });
});

describe("the page", () => {
  test("says when a setup cannot be read, and shows it on another try", async () => {
    const message = "The data could not be read";
    // The page around the form reads the simulation first, which works.
    const failing = { "simulations/get": ["", message] };
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true, failing });
    // The search gives the page the focus. The button is the first stop on it.
    await app.keyboard.press("mod+k");
    await app.type("id:search-field", "Annual billing");
    await app.waitFor("role:option[/^Annual billing by default/]");
    await app.keyboard.press("enter");
    await app.waitFor("text:The setup could not be read");
    expect(app.shows(`text:${message}`)).toBe(true);
    await still(app);
    await app.keyboard.press("tab");
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("id:setup-question");
    await onFirstField(app);
  });

  test("offers nothing to fill in while the endpoints are read", async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true, delays: { "providers/list": 1_500 } });
    await app.press("id:sidebar-new-simulation");
    expect(app.shows("id:setup-question")).toBe(false);
    await app.waitFor("id:setup-question");
    expect(app.shows("id:setup-endpoint >> text:OpenAI")).toBe(true);
  });

  test("draws a line under the title bar once it is scrolled", async () => {
    // GTK turns a wheel over the middle of the page, where a field on several lines would keep it. None is there at this height.
    const app = await newForm({ size: { width: 1180, height: 1000 } });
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
    await refused(app, "text:3 fields need your attention");
    expect(app.accessibility("id:setup-question")?.description).toBe("Write the question you want answered.");
    await still(app);
    await app.keyboard.press("a");
    expect(app.value("id:setup-question")).toBe("a");
    await app.waitFor("text:2 fields need your attention");
    await app.press("id:setup-problems");
    await still(app);
    await app.keyboard.press("b");
    expect(app.value("label:Question to ask in outcome 1")).toBe("b");
  });

  test("bring the first field into view in the smallest window, in the tallest row there is", async () => {
    const app = await newForm({ size: { width: 880, height: 560 } });
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Add outcome]");
    for (let option = 3; option <= 10; option++) await app.press("role:button[Add option to outcome 1]");
    const inView = (field: string): boolean => {
      const form = app.layout("id:setup-form")!;
      const { y, height } = app.layout(field)!;
      return y >= form.y && y + height <= form.y + form.height;
    };
    await app.press("id:setup-run");
    await refused(app, "text:2 fields need your attention");
    expect(inView("label:Question to ask in outcome 1")).toBe(true);
    expect(inView("text:Write the question for this outcome or remove it.")).toBe(true);
    await typeInto(app, "Question to ask in outcome 1", "How often?");
    await app.press("id:setup-run");
    await refused(app, "text:1 field needs your attention");
    expect(inView("label:Option 1 of outcome 1")).toBe(true);
  });

  test("open Advanced while it hides one", async () => {
    // The app holds a number to its own limits, so this takes a core with a lower one.
    const app = await newForm({ maxTemperature: 1 });
    await app.press("role:button[Advanced]");
    await app.clear("label:Temperature");
    await app.type("label:Temperature", "1.5");
    await app.press("role:button[Advanced]");
    await app.waitFor("text:1 field needs your attention");
    await app.waitFor("text:Choose a temperature between 0 and 1.");
  });

  test("an estimate that fails says so and does not stand in the way", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, UNPRICED);
    await app.waitFor("text:No estimate available. You can still run.");
    await app.press("id:setup-run");
    await app.waitFor("role:tab[Overview]");
  });
});

describe("saving", () => {
  test("is confirmed the first time and every other, as good news", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    expect(app.shows("id:setup-saved")).toBe(false);
    const confirmed = async (): Promise<void> => {
      await app.press("role:button[Save draft]");
      await app.waitFor("id:setup-saved >> text:Draft saved");
      expect(app.shows("id:setup-saved >> id:setup-saved-mark")).toBe(true);
      // The mark of a problem belongs to the count of problems, which is not there.
      expect(app.shows("id:setup-problems")).toBe(false);
    };
    await confirmed();
    await app.waitFor(row("Will members renew"));
    expect(app.shows("id:setup-saved")).toBe(true);
    await app.type("id:setup-question", " In May?");
    await app.waitFor("id:setup-saved", { state: "gone" });
    await confirmed();
    // Coming back to it later is no news.
    await app.press(row("City transit"));
    await app.press(row("Will members renew"));
    await app.waitFor("id:setup-question");
    expect(app.shows("id:setup-saved")).toBe(false);
  });
});

test("a quiet button's text stands on the edge of its column", async () => {
  const app = await newForm();
  await app.press("role:button[Add factor]");
  await typeInto(app, "Value of factor 1", "$55");
  const edge = app.layout("label:/^Value of factor 1/")!.x;
  expect(Math.abs(app.layout("text:Add note")!.x - edge) <= 1).toBe(true);
});

describe("the estimate", () => {
  test("says how far a run can go", async () => {
    const app = await newForm();
    // As the engine reckons it, see `.live/rules.test.tsx`.
    await app.waitFor("text:/^About 164–336 model calls and \\d+,000 tokens$/");
  });

  test("says when the endpoint it runs on has not been tested, and tests and changes it in place", async () => {
    const app = await newForm({ endpoints: 3 });
    const hint = "text:Not tested yet.";
    expect(app.shows(hint)).toBe(false);
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Office server]");
    await app.waitFor(hint);
    await app.press("role:button[Test Office server]");
    await app.waitFor("text:The endpoint rejected the API key (401). Choose Edit… to check the key.");
    expect(app.shows(hint)).toBe(false);
    await app.press("role:button[Edit Office server]");
    await app.press("role:dialog >> role:button[Advanced]");
    await still(app);
    await app.clear("id:endpoint-url");
    await app.type("id:endpoint-url", "https://models.example.com/v1");
    await app.type("id:endpoint-model-input", "house");
    await choose(app, "text:Use “house”");
    await app.press("id:endpoint-save");
    await app.waitFor("role:dialog", { state: "gone" });
    // What was said is about the endpoint as it was.
    await app.waitFor(hint);
    expect(app.shows("text:/^The endpoint rejected/")).toBe(false);
    expect(app.value("id:setup-model-input")).toBe("house");
    await app.press("role:button[Test Office server]");
    await app.waitFor("text:house replied in 640 ms.");
    expect(app.shows(hint)).toBe(false);
    expect(app.value(`label:${QUESTION}`)).toBe("Will members renew?");
  });

  test("says no more that the endpoint is not tested once a run got answers from it", async () => {
    for (const ends of ["finished", "stopped"]) {
      const app = await newForm({ endpoints: 0 });
      await app.press("id:setup-footer >> role:button[Add endpoint…]");
      await app.press("id:endpoint-preset");
      await choose(app, "role:option[Ollama (on this computer)]");
      await app.type("id:endpoint-model-input", "house");
      await choose(app, "text:Use “house”");
      await app.press("id:endpoint-save");
      await app.waitFor("text:Not tested yet.");
      await typeInto(app, QUESTION, FINISHED_ELSEWHERE);
      if (ends === "finished") {
        await app.press("role:button[Save draft]");
        await app.waitFor(row(FINISHED_ELSEWHERE));
        await app.waitFor("id:setup-question");
        expect(app.shows("text:Not tested yet.")).toBe(true);
        await app.type("id:setup-question", " now");
        await app.press("role:button[Save draft]");
        await app.waitFor("text:Its setup can no longer be changed. You can save your changes as a copy.");
        await app.press("role:alertdialog >> role:button[Save as copy]");
        await app.waitFor(row(`Copy of ${FINISHED_ELSEWHERE}`));
      } else {
        await app.press("id:setup-run");
        await app.press("role:button[Stop…]");
        await app.press("id:stop-run-action");
        await app.waitFor("label:Stopped");
      }
      await app.press("id:sidebar-new-simulation");
      await app.waitFor("id:setup-endpoint >> text:Ollama");
      await app.waitFor("text:Not tested yet.", { state: "gone" });
      await app.press("role:button[Settings]");
      await app.waitFor("role:group[Ollama]");
      expect(app.shows("role:group[Ollama] >> text:No key")).toBe(true);
      expect(app.shows("text:/Not tested yet/")).toBe(false);
    }
  }, 120_000);

  test("asks for one thing where only a model settles whether the key is right", async () => {
    const app = await newForm({ endpoints: 0, library: true });
    await app.press("id:setup-footer >> role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Custom endpoint]");
    await app.type("id:endpoint-key", "not-a-real-key");
    await app.type("id:endpoint-url", OPEN_LIST);
    await app.type("id:endpoint-name", "Models");
    await app.press("id:endpoint-save");
    await app.waitFor("text:Not tested yet.");
    expect(app.shows("text:Fetch its models, then choose one.")).toBe(true);
    expect(app.shows("text:/in Settings/")).toBe(false);
    await app.press("role:button[Test Models]");
    await app.waitFor("text:The endpoint replied, but did not check the key. Now choose a model, then test again.");
    await app.press("role:button[Fetch models]");
    await app.waitFor(`text:3 models found. ${WHICH_MODEL}`);
    await app.type("id:setup-model-input", "house");
    await choose(app, "text:Use “house”");
    await app.press("role:button[Test Models]");
    await app.waitFor("text:house replied in 640 ms.");
    expect(app.shows("text:Not tested yet.")).toBe(false);
  });

  test("starts with the model used last where the endpoint has no default", async () => {
    const app = await newForm({ endpoints: 3 });
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Office server]");
    expect(app.value("id:setup-model-input")).toBe("");
    await app.type("id:setup-model-input", "house");
    await choose(app, "text:Use “house”");
    await app.press("role:button[Save draft]");
    await app.waitFor(row("Will members renew"));
    await app.press("id:sidebar-new-simulation");
    await app.waitFor("id:setup-endpoint >> text:Office server");
    expect(app.value("id:setup-model-input")).toBe("house");
    // Another endpoint has its own, and this one gets the same model back.
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[OpenAI]");
    expect(app.value("id:setup-model-input")).toBe("gpt-5-mini");
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Office server]");
    expect(app.value("id:setup-model-input")).toBe("house");
  });

  test("has its two fields end at the same place, whatever the buttons beside them say", async () => {
    for (const fontScale of [1, 1.3]) {
      const app = await openFake("../FakeApp.tsx", { endpoints: 3, delays: { "providers/test": 1_000 } }, { fontScale });
      await app.press("id:sidebar-new-simulation");
      await app.waitFor("id:setup-model");
      const ends = (): number[] =>
        ["id:setup-endpoint", "id:setup-model"].map((field) => app.layout(field)!.x + app.layout(field)!.width);
      const level = (): boolean => Math.abs(ends()[0]! - ends()[1]!) < 0.5;
      await app.waitUntil(level);
      await app.press("role:button[/^Test /]");
      await app.waitFor("text:Testing…");
      await app.waitUntil(level);
    }
  });

  test("says that a service may charge, unless the endpoint is on this computer", async () => {
    const app = await newForm();
    const charge = "text:Your service may charge for these.";
    expect(app.shows(charge)).toBe(true);
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Ollama (on this computer)]");
    await app.press("id:endpoint-save");
    await app.waitFor("id:setup-endpoint >> text:Ollama");
    expect(app.shows(charge)).toBe(false);
  });

  test("clears what an edit elsewhere in the form put right", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Add outcome]");
    await typeInto(app, "Question to ask in outcome 1", "How likely?");
    await app.press("label:Scale");
    await app.clear("label:Lowest of outcome 1");
    await app.type("label:Lowest of outcome 1", "10");
    await app.press("id:setup-run");
    await refused(app, "text:Set the highest value above the lowest.");
    // One message stands for both fields. A screen reader hears it at the field.
    expect(app.accessibility("label:Highest of outcome 1")?.description).toBe("Set the highest value above the lowest.");
    await app.clear("label:Lowest of outcome 1");
    await app.type("label:Lowest of outcome 1", "1");
    await app.waitFor("text:Set the highest value above the lowest.", { state: "gone" });
  });
});

describe("a change made somewhere else", () => {
  const title = "text:This setup was changed somewhere else";
  /** A saved draft an agent changes before it is saved again. */
  const contested = async (): Promise<App> => {
    const app = await newForm();
    await typeInto(app, QUESTION, CONTESTED);
    await app.press("role:button[Save draft]");
    await app.waitFor(row(CONTESTED));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " fee");
    return app;
  };

  test("is saved over with Keep changes, and saving goes on from there", async () => {
    const app = await contested();
    await app.press("role:button[Save draft]");
    // Return and Escape save nothing and leave the form as it is.
    for (const key of ["enter", "escape"]) {
      await app.waitFor(title);
      await app.waitFor("text:Keeping your changes replaces that setup.");
      await app.keyboard.press(key);
      await app.waitFor(title, { state: "gone" });
      expect(app.value("id:setup-question")).toBe(`${CONTESTED} fee`);
      expect(app.shows("text:Draft saved")).toBe(false);
      await app.press("role:button[Save draft]");
    }
    await app.press("role:alertdialog >> role:button[Keep changes]");
    await app.waitFor("text:Draft saved");
    await app.type("id:setup-question", " now");
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Draft saved");
    expect(app.shows(title)).toBe(false);
    await app.press(row("City transit"));
    await app.press(row(CONTESTED));
    await app.waitFor("id:setup-question");
    expect(app.value("id:setup-question")).toBe(`${CONTESTED} fee now`);
  });

  test("takes the form's place with Discard changes, and can be edited on", async () => {
    const app = await contested();
    await app.press("role:button[Save draft]");
    await app.press("role:alertdialog >> role:button[Discard changes]");
    await app.waitUntil(() => app.value("id:setup-question") === AGENT_QUESTION);
    await onFirstField(app);
    await app.type("id:setup-question", " And you?");
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Draft saved");
    expect(app.shows(title)).toBe(false);
  });

  test("asks on leaving too, and Cancel stays", async () => {
    const app = await contested();
    await app.press("role:button[Settings]");
    await app.press("role:dialog >> role:button[Save draft]");
    await app.waitFor(title);
    await app.press("role:alertdialog >> role:button[Cancel]");
    expect(app.shows("role:header[Settings]")).toBe(false);
    await app.press("role:button[Settings]");
    await app.press("role:dialog >> role:button[Save draft]");
    await app.press("role:alertdialog >> role:button[Keep changes]");
    await app.waitFor("role:header[Settings]");
  });

  test("between saving and running asks as well, and Keep changes runs", async () => {
    for (const [choice, asked] of [["Keep changes", RACED], ["Discard changes", AGENT_QUESTION]] as const) {
      const app = await newForm();
      await typeInto(app, QUESTION, RACED);
      await app.press("id:setup-run");
      await app.waitFor(title);
      await app.press(`role:alertdialog >> role:button[${choice}]`);
      if (choice === "Keep changes") {
        await app.waitFor("role:tab[Overview]");
        await app.waitFor("label:Round 0 of 6");
      } else {
        await app.waitUntil(() => app.value("id:setup-question") === asked);
        expect(app.enabled("id:setup-run")).toBe(true);
      }
    }
  });

  test("says so when it was a run, whose results saving deletes", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, RUN_ELSEWHERE);
    await app.press("role:button[Save draft]");
    await app.waitFor(row(RUN_ELSEWHERE));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " now");
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Keeping your changes deletes the results of that run.");
    // A press while the dialog comes in can land beside it, which closes it.
    await still(app);
    await app.press("role:alertdialog >> role:button[Keep changes]");
    await app.waitFor("text:Draft saved");
    expect(app.count("label:Not run yet")).toBe(1);
  });

  test("goes in a copy when it was a run to the end, which fixes the setup", async () => {
    for (const act of ["role:button[Save draft]", "id:setup-run"]) {
      const app = await newForm();
      await typeInto(app, QUESTION, FINISHED_ELSEWHERE);
      await app.press("role:button[Save draft]");
      await app.waitFor(row(FINISHED_ELSEWHERE));
      await app.waitFor("id:setup-question");
      await app.type("id:setup-question", " now");
      await app.press(act);
      await app.waitFor("text:Its setup can no longer be changed. You can save your changes as a copy.");
      await app.press("role:alertdialog >> role:button[Save as copy]");
      await app.waitFor(row(`Copy of ${FINISHED_ELSEWHERE}`));
      if (act === "id:setup-run") {
        await app.waitFor("label:Round 0 of 6");
      } else {
        await app.waitFor("id:setup-saved");
        expect(app.value("id:setup-question")).toBe(`${FINISHED_ELSEWHERE} now`);
        await app.type("id:setup-question", " or never");
        await app.press("role:button[Save draft]");
        await app.waitFor("text:Draft saved");
        expect(app.shows(title)).toBe(false);
      }
      await app.press(row(FINISHED_ELSEWHERE));
      await app.waitFor("role:tab[Overview]");
    }
  });

  test("that fixed the setup is known by the button too, which saves the copy without asking", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, FINISHED_ELSEWHERE);
    await app.press("role:button[Save draft]");
    await app.waitFor(row(FINISHED_ELSEWHERE));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " now");
    await app.press("role:button[Save draft]");
    await app.waitFor("id:setup-conflict");
    await still(app);
    await app.press("role:alertdialog >> role:button[Cancel]");
    await app.waitFor("role:alertdialog", { state: "gone" });
    await app.waitFor("id:setup-footer >> role:button[Save as copy]");
    expect(app.shows("role:button[Save draft]")).toBe(false);
    // Leaving offers the same.
    await app.press("role:button[Settings]");
    await app.waitFor("role:dialog >> role:button[Save as copy]");
    await still(app);
    await app.press("role:dialog >> role:button[Cancel]");
    await app.waitFor("role:dialog", { state: "gone" });
    await still(app);
    await app.press("id:setup-footer >> role:button[Save as copy]");
    await app.waitFor(row(`Copy of ${FINISHED_ELSEWHERE}`));
    expect(app.shows("id:setup-conflict")).toBe(false);
    // The copy is a draft of its own.
    await app.waitFor("role:button[Save draft]");
  });

  test("that ended early leaves the button as it is, as saving changes this simulation", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, RUN_ELSEWHERE);
    await app.press("role:button[Save draft]");
    await app.waitFor(row(RUN_ELSEWHERE));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " now");
    await app.press("role:button[Save draft]");
    await app.waitFor("id:setup-conflict");
    await still(app);
    await app.press("role:alertdialog >> role:button[Cancel]");
    await app.waitFor("id:ran-elsewhere");
    expect(app.shows("id:setup-footer >> role:button[Save draft]")).toBe(true);
    expect(app.shows("role:button[Save as copy]")).toBe(false);
  });

  test("goes in a copy under the name typed for it, and leaves none behind when it cannot be saved", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, FINISHED_ELSEWHERE);
    await app.press("role:button[Save draft]");
    await app.waitFor(row(FINISHED_ELSEWHERE));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " now");
    await app.press("role:button[Save draft]");
    await app.waitFor("id:setup-conflict");
    await still(app);
    await app.press("role:alertdialog >> role:button[Cancel]");
    await app.waitFor("role:alertdialog", { state: "gone" });
    await app.waitFor("id:setup-footer >> role:button[Save as copy]");
    // Typed key by key, this many would take a minute on a platform.
    await app.paste("id:setup-question", { text: " or never".repeat(300) });
    await app.press("id:setup-footer >> role:button[Save as copy]");
    await app.waitFor("text:Shorten the question to 2,000 characters.");
    const asked = JSON.parse(app.storage()["test.asked"] ?? "{}") as Record<string, number>;
    expect([asked["simulations/duplicate"], asked["simulations/delete"]]).toEqual([1, 1]);
    await app.clear("id:setup-question");
    await app.type("id:setup-question", "A shorter one?");
    await app.clear("id:setup-name");
    await app.type("id:setup-name", "Mine");
    await app.press("id:setup-footer >> role:button[Save as copy]");
    await app.waitFor(row("Mine"));
    expect(app.shows("role:treeitem[/^Copy of /]")).toBe(false);
  });

  test("goes in a copy too while the run elsewhere goes on", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, RUNNING_ELSEWHERE);
    await app.press("role:button[Save draft]");
    await app.waitFor(row(RUNNING_ELSEWHERE));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " now");
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Its setup can no longer be changed. You can save your changes as a copy.");
    await app.press("role:alertdialog >> role:button[Save as copy]");
    await app.waitFor(row(`Copy of ${RUNNING_ELSEWHERE}`));
    await app.waitFor("id:setup-saved");
    expect(app.value("id:setup-question")).toBe(`${RUNNING_ELSEWHERE} now`);
    await app.press(row(RUNNING_ELSEWHERE));
    await app.waitFor("role:button[Stop…]");
  });

  test("is not what a run of the form is: its copy, and it once stopped, save and run again unasked", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Save draft]");
    await app.waitFor(row("Will members renew"));
    await app.waitFor("id:setup-question");
    await app.press("id:setup-run");
    await app.waitFor("role:button[Stop…]");

    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Duplicate]");
    await app.waitFor(row("Copy of Will members renew"));
    await app.waitFor("id:setup-question");
    for (const more of [" In May?", " Or June?"]) {
      await app.type("id:setup-question", more);
      await app.press("role:button[Save draft]");
      await app.waitFor("text:Draft saved");
      expect(app.shows("role:alertdialog")).toBe(false);
    }

    // The original started once, so its revision is past the one its form had.
    await app.press(row("Will members renew"));
    const stop = async (): Promise<void> => {
      await app.press("role:button[Stop…]");
      await app.press("id:stop-run-action");
      await app.waitFor("role:button[Run again…]");
      await still(app);
    };
    await stop();
    await app.press("role:button[Run again…]");
    await app.press("role:button[Delete and run]");
    await app.waitFor("role:button[Stop…]");
    await still(app);
    await stop();
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Edit Setup]");
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " Really?");
    await app.press("role:button[Save draft]");
    await app.press("role:button[Delete and save]");
    await app.waitFor("text:Draft saved");
    expect(app.shows(title)).toBe(false);
    await app.press("id:setup-run");
    await app.waitFor("role:button[Stop…]");
    expect(app.shows(title)).toBe(false);
  });

  test("in the sidebar of this window asks nothing", async () => {
    const app = await editSetup("Annual billing by default", "Open");
    await app.waitFor("id:setup-question");
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Rename…]");
    await app.type("id:name-field", "Yearly billing");
    await app.keyboard.press("enter");
    await app.waitFor(row("Yearly billing"));
    await app.type("id:setup-question", " Soon?");
    await app.press("role:button[Save draft]");
    await app.waitFor("text:Draft saved");
    expect(app.shows(title)).toBe(false);
    expect(app.shows(row("Yearly billing"))).toBe(true);
  });
});

describe("the model", () => {
  test("that nobody chose is asked for, with the way to the list of them", async () => {
    const app = await newForm({ endpoints: 3 });
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Office server]");
    expect(app.shows("text:Fetch its models, then choose one.")).toBe(true);
    expect(app.shows(`text:${WHICH_MODEL}`)).toBe(false);
    await app.type("id:setup-model-input", "house");
    await choose(app, "text:Use “house”");
    expect(app.shows("text:Fetch its models, then choose one.")).toBe(false);
  });

  test("list says how many came, to a screen reader too", async () => {
    const app = await newForm();
    await app.press("role:button[Fetch models]");
    await app.waitFor("role:status[3 models found.]");
  });

  test("section says when the endpoints cannot be read, and shows them on another try", async () => {
    const message = "The data could not be read";
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true, failing: { "providers/list": Array<string>(2).fill(message) } });
    await app.press("id:sidebar-new-simulation");
    await app.waitFor(`text:${message}`);
    await app.press("role:button[Try again]");
    await app.waitFor("id:setup-endpoint");
    expect(app.shows(`text:${message}`)).toBe(false);
    // The choice is in the place of the button.
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("role:option[OpenAI]");
  });

  test("is the endpoint's default one, and can be typed", async () => {
    const app = await newForm();
    expect(app.value("id:setup-model-input")).toBe("gpt-5-mini");
    await app.clear("id:setup-model-input");
    await app.type("id:setup-model-input", "house-model");
    await choose(app, "text:Use “house-model”");
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Save draft]");
    await app.waitFor(row("Will members renew"));
    await app.waitFor("id:setup-model-input");
    expect(app.value("id:setup-model-input")).toBe("house-model");
  });

  test("says nothing about one endpoint's models under another", async () => {
    const app = await newForm({ endpoints: 2, delays: { "providers/models": 400 } });
    await app.press("role:button[Fetch models]");
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Ollama]");
    // The button is there again at once, and the answer to this press is the only one to come.
    await app.press("role:button[Fetch models]");
    await app.waitFor("text:2 models found.");
    expect(app.shows("text:3 models found.")).toBe(false);
  });

  test("without an endpoint, adds one from the form and uses it", async () => {
    const app = await newForm({ endpoints: 0 });
    expect(app.shows("text:An endpoint connects Current to the AI that plays the people.")).toBe(true);
    await typeInto(app, QUESTION, "Will members renew?");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("text:Add an endpoint first.");
    await app.press("id:setup-footer >> role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Ollama (on this computer)]");
    await app.press("role:button[Fetch models]");
    await app.waitFor("text:/models found/");
    await app.press("id:endpoint-model");
    await choose(app, "role:option[llama3.3]");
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

  test("comes back from the settings to the draft that was saved on the way there", async () => {
    const app = await newForm();
    await typeInto(app, QUESTION, "Will members leave?");
    await app.press("role:button[Settings]");
    await app.press("role:dialog >> role:button[Save draft]");
    await app.waitFor("role:header[Settings]");
    await app.press("role:button[Back]");
    await app.waitFor(`label:${QUESTION}`);
    expect(app.value(`label:${QUESTION}`)).toBe("Will members leave?");
    expect(app.shows("role:header[Will members leave]")).toBe(true);
    // Saved again, it is the same draft.
    await typeInto(app, QUESTION, " Soon?");
    await app.press("role:button[Save draft]");
    await app.waitFor("id:setup-saved");
    expect(app.count(row("Will members leave"))).toBe(1);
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
    await app.waitFor("role:button[Duplicate]");
    expect(app.shows("text:$49, up from $39")).toBe(true);
    expect(app.shows("id:setup-run")).toBe(false);
    await app.press("role:button[Duplicate]");
    await app.waitFor(row("Copy of Raise the monthly plan to $49"));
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
