import { describe, expect, test, type App } from "nsh/test";
import { REMOTE } from "../fake-core";
import { headless, headlessTest } from "../kind";
import { choose, openFake } from "../open-fake";

const row = (name: string): string => `role:treeitem[${name}]`;

async function library(storage: Record<string, string> = {}): Promise<App> {
  const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true }, { storage });
  await app.waitFor(row("Pricing changes"));
  await app.press("label:Expand Pricing changes");
  await app.press("label:Expand City transit");
  return app;
}
const menu = async (app: App, name: string, item: string): Promise<void> => {
  // The menu before this one has the same entries.
  await app.waitUntil(() => app.count("role:menu") === 0);
  await app.rightClick(`role:tree >> text:${name}`);
  await choose(app, `role:menuitem[${item}]`);
};

describe("a row", () => {
  test("marks every status except completed", async () => {
    const app = await library();
    expect(app.count("label:Not run yet")).toBe(1);
    expect(app.count("label:/^Failed: The endpoint rejected the API key/")).toBe(1);
    // What the endpoint said itself comes after, as its own words.
    expect(app.accessibility("label:/^Failed/")?.description).toBe(`The endpoint answered: “${REMOTE}”`);
    expect(app.count("label:Stopped")).toBe(1);
    expect(app.count("label:Round 4 of 8")).toBe(1);
    expect(app.count("label:Completed")).toBe(0);
    expect(app.count("label:Running")).toBe(0);
  });

  test("takes a new name in place, and Escape keeps the old one", async () => {
    const app = await library();
    await menu(app, "City transit", "Rename");
    await app.clear("id:rename-field");
    await app.type("id:rename-field", "Harbour traffic");
    await app.submit("id:rename-field");
    await app.waitFor(row("Harbour traffic"));

    await menu(app, "Remove the free tier", "Rename");
    await app.type("id:rename-field", " for good");
    await app.keyboard.press("escape");
    await app.waitFor("id:rename-field", { state: "gone" });
    expect(app.shows(row("Remove the free tier"))).toBe(true);
  });

  test("keeps the end of a name in view when another one starts the same", async () => {
    const app = await library();
    expect(app.count("role:tree >> text:Remove the free tier")).toBe(1);
    await menu(app, "Annual billing by default", "Rename");
    await app.clear("id:rename-field");
    await app.type("id:rename-field", "Remove the free tier in every city");
    await app.submit("id:rename-field");
    await app.waitFor(row("Remove the free tier in every city"));
    // One text, so that nothing but a space is between the dots and the end. Headless, no text is ever too wide.
    await app.waitFor(headless ? "role:tree >> text:Remove the free tier in every city" : "role:tree >> text:/^R[^…]*[^ …]… in every city$/");
    // The other name has its end in view too, whole or not as the font has it.
    expect(app.count("role:tree >> text:/^R[^…]*(… |the free )tier$/")).toBe(1);
  });

  test("is renamed with Return, and a space stays open", async () => {
    const app = await library();
    await app.press(row("City transit"));
    const open = () => app.accessibility(row("City transit"))?.expanded;
    const before = open();
    await app.keyboard.press("enter");
    await app.waitFor("id:rename-field");
    expect(open()).toBe(before);
    await app.keyboard.press("escape");
    await app.waitFor("id:rename-field", { state: "gone" });
  });

  test("moves a simulation to another space", async () => {
    const app = await library();
    await app.rightClick("role:tree >> text:Annual billing by default");
    await app.press("role:menuitem[Move to Space]");
    await choose(app, "role:menuitem[City transit]");
    await app.waitUntil(() => app.shows(row("Annual billing by default")));
    await app.press("label:Collapse Pricing changes");
    expect(app.shows(row("Annual billing by default"))).toBe(true);
  });

  test("names what goes with a space before deleting it", async () => {
    const app = await library();
    await menu(app, "City transit", "Delete…");
    expect(app.shows("text:Delete “City transit” and its 3 simulations?")).toBe(true);
    await app.press("role:button[Delete space]");
    await app.waitFor(row("City transit"), { state: "gone" });
  });
});

describe("moving a simulation", () => {
  const start = async (app: App, name: string): Promise<void> => {
    await app.rightClick(`role:tree >> text:${name}`);
    await app.press("role:menuitem[Move to Space]");
  };

  test("opens the space it goes to", async () => {
    const app = await library();
    await app.press("label:Collapse City transit");
    await start(app, "Annual billing by default");
    await choose(app, "role:menuitem[City transit]");
    await app.waitFor(row("Contactless fares only"));
    expect(app.shows(row("Annual billing by default"))).toBe(true);
  });

  test("makes a new space for it", async () => {
    const app = await library();
    await start(app, "Annual billing by default");
    await choose(app, "role:menuitem[New Space…]");
    await app.type("id:name-field", "Billing");
    await app.press("role:button[Create and move]");
    await app.waitFor(row("Billing"));
    await app.press("label:Collapse Pricing changes");
    await app.waitUntil(() => app.shows(row("Annual billing by default")));
  });
});

test("Escape leaves the settings for the page before them", async () => {
  const app = await library();
  await app.press(row("City transit"));
  await app.keyboard.press("mod+,");
  await app.waitFor("role:header[Settings]");
  await app.keyboard.press("escape");
  await app.waitFor("role:header[City transit]");
});

describe("the search", () => {
  test("tells screen readers what is found and which result Return opens", async () => {
    const app = await library();
    await app.keyboard.press("mod+k");
    await app.type("id:search-field", "harbour");
    await app.waitFor("text:1 result");
    expect(app.accessibility("role:option")?.name).toBe("Close Harbour Street to cars, City transit");
    expect(app.accessibility("id:search-field")?.role).toBe("combobox");
    // Filled with the accent, as a shade of grey would not tell it from the others.
    expect(app.viewStyle("role:option")?.backgroundColor).toBe("#006fe8ff");
    expect(app.spanStyle("role:option >> text:Close Harbour Street to cars").color).toBe("#ffffffff");
    await app.type("id:search-field", " zzz");
    await app.waitUntil(() => app.count("role:option") === 0);
    expect(app.accessibility("role:dialog >> role:status")?.name).toBe("Nothing matches “harbour zzz”");
  });

  test("keeps the chosen result in view", async () => {
    const app = await library();
    await app.keyboard.press("shift+mod+n");
    await app.keyboard.press("escape");
    for (let nth = 0; nth < 8; nth += 1) {
      await app.press(row("Close Harbour Street to cars"));
      await app.keyboard.press("mod+d");
      await app.waitUntil(() => app.count("role:treeitem[/^Copy /]") === nth + 1);
    }
    await app.keyboard.press("mod+k");
    await app.waitFor("role:option");
    // Up from the first result goes around to the last one.
    await app.keyboard.press("up");
    const last = () => app.layout(`role:option >> nth=${app.count("role:option") - 1}`);
    const field = app.layout("id:search-field")!;
    await app.waitUntil(() => {
      const shown = last();
      return shown !== null && shown.y + shown.height <= field.y + field.height + 345;
    });
  });
});

test("search finds a simulation by its question and shows it", async () => {
  const app = await library();
  await app.keyboard.press("mod+k");
  await app.type("id:search-field", "leave the car");
  await app.waitFor("text:/leave the car at home/");
  await app.submit("id:search-field");
  await app.waitFor("role:header[Night buses every 20 minutes]");
});

describe("the shortcuts", () => {
  test("act on the simulation on screen, and only where they apply", async () => {
    const app = await library();
    await app.keyboard.press("mod+d");
    expect(app.count("role:treeitem[/^Copy /]")).toBe(0);
    await app.press(row("Close Harbour Street to cars"));
    await app.keyboard.press("mod+2");
    expect(app.accessibility("role:tab[Simulation]")?.selected).toBe(true);
    await app.keyboard.press("mod+1");
    expect(app.accessibility("role:tab[Overview]")?.selected).toBe(true);
    await app.keyboard.press("mod+d");
    await app.waitFor(row("Copy of Close Harbour Street to cars"));

    await app.press(row("Remove the free tier"));
    await app.keyboard.press("mod+.");
    await app.press("id:stop-run-action");
    await app.waitUntil(() => app.count("label:Stopped") === 2);
    await app.keyboard.press("mod+r");
    await app.waitFor("text:Run “Remove the free tier” again?");
    await app.press("role:button[Delete and run]");
    await app.waitUntil(() => app.count("label:Stopped") === 1);
  });

  test("delete after asking, and make a space", async () => {
    const app = await library();
    await app.press(row("Contactless fares only"));
    await app.keyboard.press("mod+backspace");
    await app.waitFor("text:Delete “Contactless fares only”?");
    await app.press("role:button[Delete simulation]");
    await app.waitFor(row("Contactless fares only"), { state: "gone" });
    await app.keyboard.press("shift+mod+n");
    await app.waitFor("role:button[Create space]");
  });

  test("run and save the form on screen, with what it holds", async () => {
    const app = await library();
    await app.keyboard.press("mod+n");
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", "Will members renew?");
    await app.keyboard.press("mod+s");
    await app.waitFor(row("Will members renew"));
    await app.waitFor("id:setup-question");
    await app.type("id:setup-question", " And why?");
    await app.keyboard.press("mod+r");
    await app.waitFor("role:tab[Overview]");
  });
});

test("the app opens the simulation that was open last", async () => {
  const first = await library();
  await first.press(row("Close Harbour Street to cars"));
  const last = first.storage()["simulation.last"];
  expect(last).toBeTruthy();
  const again = await openFake("../FakeApp.tsx", { endpoints: 1, library: true }, { storage: { "simulation.last": last! } });
  await again.waitFor("role:header[Close Harbour Street to cars]");
});

headlessTest("the lists are read while the app is in view, and not in the background", async () => {
  // Without a run: one that goes on is followed in the background too, to tell when it ends.
  const app = await openFake("../FakeApp.tsx", { library: true, ending: { at: 1, status: "completed" } }, { clock: {} });
  // A platform's own app is in view or not as its window is.
  if (!app.clock) return;
  const reads = (): number => JSON.parse(app.storage()["test.asked"] ?? "{}")["simulations/list"] ?? 0;
  const minute = async (): Promise<number> => {
    const before = reads();
    await app.clock?.runFor(60_000);
    return reads() - before;
  };
  expect((await minute()) > 3).toBe(true);
  await app.setLifecycle("background");
  expect((await minute()) <= 1).toBe(true);
  expect(await minute()).toBe(0);
  const before = reads();
  await app.setLifecycle("active");
  await app.waitUntil(() => reads() > before);
  expect((await minute()) > 3).toBe(true);
});
