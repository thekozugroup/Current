import { afterEach, beforeEach, describe, expect, open, test, type App, type OpenOptions } from "nsh/test";
import { NOT_WRITTEN, UNSAVABLE, USUAL_FOLDER } from "./fake-core";
import { choose, openFake } from "./open-fake";

const desktop: OpenOptions = { platform: "linux", width: 1180, height: 780 };

/** Opens the app as a first run and loads the sample space from the empty state. */
async function openWithSample(options: OpenOptions = {}): Promise<App> {
  const app = await open("./FakeApp.tsx", { ...desktop, ...options });
  await app.waitFor("role:button[Load sample space]");
  await app.press("role:button[Load sample space]");
  await app.waitFor("role:treeitem[Pricing changes]");
  return app;
}

const row = (name: string): string => `role:treeitem[${name}]`;
const selected = (app: App, name: string): boolean | undefined => app.accessibility(row(name))?.selected;

describe("a first run", () => {
  test("offers an endpoint and the sample space", async () => {
    const app = await open("./FakeApp.tsx", desktop);
    await app.waitFor("role:button[Load sample space]");
    expect(app.shows("text:No spaces yet")).toBe(true);
    await app.press("role:button[Add endpoint…]");
    await app.waitFor("id:endpoint-preset");
  });

  test("creates a first space and shows it", async () => {
    const app = await open("./FakeApp.tsx", desktop);
    await app.waitFor("text:No spaces yet");
    await app.press("label:New space");
    expect(app.enabled("role:button[Create space]")).toBe(false);
    await app.type("id:name-field", "Harbour study");
    await app.press("role:button[Create space]");
    await app.waitFor(row("Harbour study"));
    expect(app.shows("role:header[Harbour study]")).toBe(true);
    expect(app.shows("text:No simulations yet")).toBe(true);
  });
});

describe("the home page", () => {
  test("says when the spaces cannot be read, and reads them again", async () => {
    const app = await openFake("./FakeApp.tsx", { library: true, failing: { "spaces/list": Array<string>(4).fill("The data could not be read") } });
    await app.waitFor("text:Your spaces could not be read");
    expect(app.shows("role:button[Load sample space]")).toBe(false);
    // Coming to the front reads them as well, so how many tries are left is not the same everywhere.
    for (let tries = 0; tries < 4 && app.shows("text:Your spaces could not be read"); tries += 1) {
      await app.press("role:region >> role:button[Reload spaces]");
    }
    await app.waitFor("text:No simulation selected");
    expect(app.shows("role:alert")).toBe(false);
  });

  test("offers nothing until it knows what there is", async () => {
    const app = await openFake("./FakeApp.tsx", { library: true, delays: { "spaces/list": 1_000 } });
    expect(app.count("role:button[Load sample space]") + app.count("text:No simulation selected")).toBe(0);
    await app.waitFor("text:No simulation selected");
  });
});

describe("the shell", () => {
  let app: App;
  beforeEach(async () => {
    app = await openWithSample();
  });
  afterEach(() => {
    // Nothing here fails, so nothing may say it did.
    expect(app.shows("role:alert")).toBe(false);
  });

  test("expands a space, opens a simulation and switches its tabs", async () => {
    await app.press("label:Expand City transit");
    await app.press(row("Close Harbour Street to cars"));
    expect(app.shows("role:header[Close Harbour Street to cars]")).toBe(true);
    expect(selected(app, "Close Harbour Street to cars")).toBe(true);
    expect(app.accessibility("role:tab[Overview]")?.selected).toBe(true);

    await app.press("role:tab[Simulation]");
    expect(app.accessibility("role:tab[Simulation]")?.selected).toBe(true);
    expect(app.accessibility("role:tab[Overview]")?.selected).toBe(false);
    expect(app.shows("role:tabpanel >> role:header[Simulation]")).toBe(true);
  });

  test("moves through the tree with the keyboard", async () => {
    await app.press(row("Pricing changes"));
    const open = () => app.accessibility(row("Pricing changes"))?.expanded;
    if (!open()) await app.keyboard.press("right");
    expect(open()).toBe(true);
    await app.keyboard.press("down");
    expect(selected(app, "Annual billing by default")).toBe(true);
    await app.keyboard.press("down");
    expect(selected(app, "Remove the free tier")).toBe(true);
    await app.keyboard.press("left");
    expect(app.shows("role:header[Pricing changes]")).toBe(true);
    await app.keyboard.press("left");
    expect(open()).toBe(false);
  });

  test("a press shows an open space, and the next one closes it", async () => {
    const open = () => app.accessibility(row("Pricing changes"))?.expanded;
    await app.press(row("Remove the free tier"));
    await app.press(row("Pricing changes"));
    expect(app.shows("role:header[Pricing changes]")).toBe(true);
    expect(open()).toBe(true);
    await app.press(row("Pricing changes"));
    expect(open()).toBe(false);
  });

  test("hides and shows the sidebar, and keeps its actions in reach", async () => {
    expect(app.shows("id:titlebar-new-simulation")).toBe(false);
    await app.press("label:Hide sidebar");
    expect(app.shows("role:tree")).toBe(false);
    expect(app.shows("id:titlebar-new-simulation")).toBe(true);
    await app.keyboard.press("mod+\\");
    expect(app.shows("role:tree")).toBe(true);
    expect(app.storage()["sidebar.visible"]).toBe("true");
  });

  test("answers its shortcuts", async () => {
    await app.keyboard.press("mod+n");
    expect(app.shows("role:header[New simulation]")).toBe(true);
    await app.keyboard.press("mod+,");
    expect(app.shows("role:header[Settings]")).toBe(true);
    await app.keyboard.press("mod+k");
    expect(app.shows("id:search-field")).toBe(true);
    await app.keyboard.press("escape");
    expect(app.shows("id:search-field")).toBe(false);
  });

  test("finds a simulation by name and shows it in the tree", async () => {
    await app.keyboard.press("mod+k");
    await app.type("id:search-field", "night");
    await app.submit("id:search-field");
    expect(app.shows("role:header[Night buses every 20 minutes]")).toBe(true);
    expect(selected(app, "Night buses every 20 minutes")).toBe(true);
  });

  test("renames, duplicates and deletes from the page's menu", async () => {
    await app.press("label:Expand City transit");
    await app.press(row("Close Harbour Street to cars"));

    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Rename…]");
    await app.clear("id:name-field");
    await app.type("id:name-field", "Pedestrian harbour");
    await app.press("role:button[Rename simulation]");
    await app.waitFor("role:header[Pedestrian harbour]");
    expect(app.shows(row("Pedestrian harbour"))).toBe(true);

    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Duplicate]");
    await app.waitFor("role:header[Copy of Pedestrian harbour]");

    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Delete…]");
    await app.press("role:button[Delete simulation]");
    await app.waitFor(row("Copy of Pedestrian harbour"), { state: "gone" });
    expect(app.shows("role:header[City transit]")).toBe(true);
  });

  test("says what went wrong when a change fails", async () => {
    await app.press("label:New space");
    await app.type("id:name-field", UNSAVABLE);
    await app.press("role:button[Create space]");
    await app.waitFor(`text:${NOT_WRITTEN}`);
    await app.press("role:button[Dismiss]");
    expect(app.shows("role:alert")).toBe(false);
  });

  test("starts a simulation in the space its row's plus names", async () => {
    await app.hover(row("City transit"));
    await app.press("label:New simulation in City transit");
    expect(app.shows("role:header[New simulation]")).toBe(true);
    expect(app.shows("text:City transit >> nth=1")).toBe(true);
  });

  test("shows a run's progress as rounds", async () => {
    expect(app.count("label:Round 4 of 8")).toBe(1);
  });

  test("shows the core's version and data folder", async () => {
    await app.keyboard.press("mod+,");
    await app.press("role:tab[About]");
    await app.waitFor("text:Version 0.1.0");
    await app.press("role:tab[General]");
    await app.waitUntil(() => app.texts().includes(USUAL_FOLDER));
  });
});
