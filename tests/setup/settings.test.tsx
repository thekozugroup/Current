import { describe, expect, test, type App } from "nsh/test";
import { PLAIN, REFUSED } from "../fake-core";
import type { Setting } from "../FakeApp";
import { headless, openFake } from "../open-fake";

async function settings(section: string, setting: Setting = {}): Promise<App> {
  const app = await openFake("../FakeApp.tsx", { library: true, ...setting });
  await app.press("role:button[Settings]");
  await app.press(`role:tab[${section}]`);
  return app;
}

const KEY = "not-a-real-key";
const setAddress = async (app: App, address: string): Promise<void> => {
  await app.clear("id:endpoint-url");
  await app.type("id:endpoint-url", address);
};

const addCustom = async (app: App): Promise<void> => {
  await app.press("role:button[Add endpoint…]");
  await app.press("id:endpoint-preset");
  await app.press("role:option[Custom endpoint]");
};

describe("endpoints", () => {
  test("adds one from a preset, tests it and lists it", async () => {
    const app = await settings("Endpoints");
    expect(app.shows("text:No endpoints yet. Add one to run a simulation.")).toBe(true);
    await app.press("role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await app.press("role:option[Anthropic]");
    // What the preset knows waits in Advanced.
    expect(app.shows("id:endpoint-url")).toBe(false);
    expect(app.value("id:endpoint-name")).toBe("Anthropic");
    await app.press("role:dialog >> role:button[Advanced]");
    expect(app.value("id:endpoint-url")).toBe("https://api.anthropic.com");
    expect(app.accessibility("label:Anthropic")?.pressed).toBe("true");
    await app.press("role:link[Get a key from Anthropic]");
    expect(app.openedUrls()).toEqual(["https://platform.claude.com/settings/keys"]);
    await app.type("id:endpoint-key", KEY);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:gpt-5-mini replied in 640 ms.");
    await app.press("id:endpoint-save");
    await app.waitFor("text:Key saved");
    expect(app.shows("text:Anthropic · api.anthropic.com · gpt-5-mini")).toBe(true);
    // The key is in no text and no field once it is saved.
    await app.press("role:button[Edit]");
    expect(app.value("id:endpoint-key")).toBe("");
    expect(app.texts().some((text) => text.includes(KEY))).toBe(false);
  });

  test("says why an endpoint cannot be saved, at the field", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await app.press("id:endpoint-save");
    await app.waitFor("text:Give the endpoint a name.");
    await app.type("id:endpoint-name", "Office");
    expect(app.shows("text:Give the endpoint a name.")).toBe(false);
    await app.press("id:endpoint-save");
    await app.waitFor("text:Enter an address that starts with http:// or https://.");
  });

  test("shows a refused key and an address without encryption", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await app.type("id:endpoint-name", "Office");
    await app.type("id:endpoint-key", KEY);
    await setAddress(app, REFUSED);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/key is missing or wrong/");
    await setAddress(app, PLAIN);
    expect(app.shows("text:/key is missing or wrong/")).toBe(false);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:The key is sent unencrypted to models.example.com.");
    await app.press("id:endpoint-save");
    await app.waitFor("role:list[Endpoints]");
    expect(app.shows("role:list[Endpoints] >> text:/unencrypted/")).toBe(true);
  });

  test("keeps a saved key unless told to remove it", async () => {
    const app = await settings("Endpoints", { endpoints: 1 });
    await app.press("role:button[Edit]");
    await app.type("id:endpoint-name", " work");
    await app.press("id:endpoint-save");
    await app.waitFor("text:OpenAI work");
    expect(app.shows("text:Key saved")).toBe(true);
    await app.press("role:button[Edit]");
    await app.press("role:button[Remove saved key]");
    await app.press("id:endpoint-save");
    await app.waitFor("text:No key");
  });

  test("tests from the list and deletes after asking", async () => {
    const app = await settings("Endpoints", { endpoints: 3 });
    await app.press("role:group[Office server] >> role:button[Test]");
    await app.waitFor("role:group[Office server] >> text:/key is missing or wrong/");
    expect(app.shows("text:No key, $OFFICE_KEY is not set")).toBe(true);
    await app.press("role:button[Delete Office server]");
    expect(app.shows("text:/Results of past runs stay/")).toBe(true);
    await app.press("role:button[Delete endpoint]");
    await app.waitFor("role:group[Office server]", { state: "gone" });
  });

  test("shows a custom endpoint's address, and a local service's key only in Advanced", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    expect(app.shows("id:endpoint-url")).toBe(true);
    expect(app.shows("id:endpoint-key")).toBe(true);
    expect(app.shows("id:endpoint-env")).toBe(false);
    await app.press("id:endpoint-preset");
    await app.press("role:option[Ollama]");
    expect(app.shows("id:endpoint-url")).toBe(false);
    expect(app.shows("id:endpoint-key")).toBe(false);
    await app.press("role:dialog >> role:button[Advanced]");
    expect(app.shows("id:endpoint-key")).toBe(true);
    expect(app.shows("id:endpoint-env")).toBe(true);
  });

  test("opens Advanced for a problem inside it", async () => {
    const app = await settings("Endpoints");
    await app.press("role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await app.press("role:option[OpenAI]");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.clear("id:endpoint-url");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.waitFor("id:endpoint-url", { state: "gone" });
    await app.press("id:endpoint-save");
    await app.waitFor("text:Enter an address that starts with http:// or https://.");
  });

  test("shows an endpoint with an address of its own in full, and a known service in short", async () => {
    const app = await settings("Endpoints", { endpoints: 3 });
    await app.press("role:group[OpenAI] >> role:button[Edit]");
    await app.waitFor("id:endpoint-name");
    expect(app.shows("id:endpoint-url")).toBe(false);
    await app.press("role:button[Cancel]");
    await app.press("role:group[Office server] >> role:button[Edit]");
    await app.waitFor("id:endpoint-url");
  });

  test("Escape closes the sheet", async () => {
    const app = await settings("Endpoints");
    await app.press("role:button[Add endpoint…]");
    await app.keyboard.press("escape");
    await app.waitFor("id:endpoint-preset", { state: "gone" });
  });
});

describe("the other sections", () => {
  test("change the appearance and show the data folder", async () => {
    const app = await settings("General");
    await app.press("label:Dark");
    expect(app.storage().appearance).toBe('"dark"');
    await app.waitFor("text:data/current");
    await app.press("role:button[Copy path]");
    expect(app.clipboard()).toBe("data/current");
    expect(app.shows("role:button[Copied]")).toBe(true);
    await app.press("role:button[Show in file manager]");
    expect(app.storage()["test.shown"]).toBe("data/current");
  });

  test("give the MCP server's configuration with its path", async () => {
    const path = "/Applications/My Apps/current-mcp";
    const app = await settings("MCP server", { mcpServer: path });
    await app.waitFor("text:Program");
    await app.waitUntil(() => app.texts().includes(path));
    await app.press("role:button[Copy] >> nth=1");
    expect(app.clipboard()).toBe(`claude mcp add --transport stdio current -- "${path}"`);
    await app.press("role:button[Copy] >> nth=1");
    expect(JSON.parse(app.clipboard() ?? "")).toEqual({ mcpServers: { current: { command: path } } });
    expect(app.shows("text:/cannot add or change one/")).toBe(true);
  });

  test("say how to build the MCP server when it is missing", async () => {
    const app = await settings("MCP server");
    await app.waitFor("text:cargo build --release -p current-mcp");
  });

  test("name the folder's button as the system does", async () => {
    // A platform's own app is on that platform and no other.
    if (!headless(await settings("General"))) return;
    for (const [platform, label] of [["macos", "Show in Finder"], ["windows", "Show in File Explorer"]] as const) {
      const app = await openFake("../FakeApp.tsx", { library: true }, { platform });
      await app.keyboard.press("mod+,");
      await app.press("role:tab[General]");
      await app.waitFor(`role:button[${label}]`);
    }
  });

  test("tell the version and link to the source", async () => {
    const app = await settings("About");
    await app.waitFor("text:Version 0.1.0");
    await app.press("role:link[Source code]");
    expect(app.openedUrls()).toEqual(["https://github.com/thekozugroup/Current"]);
  });
});
