/**
 * Pictures of the setup side in both appearances, kept by
 * `nsh test tests/setup/screens.test.tsx --target linux --headless` as `.nsh/shot-setup-*.png`.
 */
import { test, type App } from "nsh/test";
import { PLAIN, REFUSED } from "../fake-core";
import type { Setting } from "../FakeApp";
import { openFake } from "../open-fake";
import { shoot } from "../shoot";
import { fillScenario, typeInto } from "./fill";

const small = { width: 880, height: 560 };
const tall = { width: 1180, height: 2500 };
const large = { width: 1600, height: 1000 };

for (const colorScheme of ["light", "dark"] as const) {
  const take = (app: App, name: string): Promise<void> => shoot(app, `setup-${name}-${colorScheme}`);
  const newForm = async (setting: Setting): Promise<App> => {
    const app = await openFake("../FakeApp.tsx", setting, { colorScheme });
    await app.waitFor("role:treeitem[Pricing changes]");
    await app.press("id:sidebar-new-simulation");
    await app.waitFor("text:/model calls/");
    return app;
  };

  test(`the form in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 2, library: true });
    await take(app, "form-empty");
    await fillScenario(app);
    await app.waitUntil(() => app.count("text:12 people") === 2);
    await take(app, "form-filled");
  }, 120_000);

  // The whole form at once, in a window taller than any screen.
  test(`all of the form in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 2, library: true, size: tall });
    await take(app, "form-empty-whole");
    await fillScenario(app);
    await app.press("role:button[Advanced]");
    await app.wait(400);
    await take(app, "form-filled-whole");
    const without = await newForm({ library: true, size: tall });
    await take(without, "form-no-endpoint-whole");
  }, 120_000);

  test(`the form's problems in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 2, library: true, size: tall });
    await app.press("role:button[Add segment]");
    await app.press("role:button[Add outcome]");
    await app.press("role:button[Add event]");
    await typeInto(app, "Name of factor 1", "Closed day");
    await app.press("id:setup-run");
    await app.waitFor("text:/fields need your attention/");
    await take(app, "form-errors-whole");
    const usual = await newForm({ endpoints: 2, library: true });
    await usual.press("id:setup-run");
    await usual.waitFor("text:/needs your attention/");
    await take(usual, "form-errors");
  }, 120_000);

  test(`the form without an endpoint in ${colorScheme}`, async () => {
    const app = await newForm({ library: true });
    await typeInto(app, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
    await app.press("id:setup-run");
    await app.waitFor("text:/needs your attention/");
    await app.wait(400);
    await take(app, "form-no-endpoint");
  }, 120_000);

  test(`the estimate's warnings in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 1, library: true });
    await typeInto(app, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("label:Name of segment 3");
    await app.clear("id:setup-size");
    await app.type("id:setup-size", "6");
    await app.waitFor("text:/gets 2 people/");
    await take(app, "form-warning");
  }, 120_000);

  test(`a setup to read in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true }, { colorScheme });
    await app.press("label:Expand Pricing changes");
    await app.press("role:treeitem[Raise the monthly plan to $49]");
    await app.press("id:page-menu");
    await app.press("role:menuitem[Show Setup]");
    await app.waitFor("role:button[Duplicate to change]");
    await take(app, "form-read-only");
  }, 120_000);

  test(`leaving and discarding in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 1, library: true });
    await typeInto(app, "What do you want to find out?", "Will members renew?");
    await app.press("role:treeitem[Pricing changes]");
    await app.waitFor("role:button[Leave without saving]");
    await take(app, "form-leaving");
  }, 120_000);

  for (const [name, size] of [["880", small], ["1600", large]] as const) {
    test(`the form at ${name} in ${colorScheme}`, async () => {
      const app = await newForm({ endpoints: 2, library: true, size });
      await take(app, `form-${name}`);
      await fillScenario(app);
      await take(app, `form-filled-${name}`);
    }, 120_000);
  }

  const openSettings = async (app: App, section: string): Promise<void> => {
    await app.press("role:button[Settings]");
    await app.press(`role:tab[${section}]`);
  };

  test(`endpoints in ${colorScheme}`, async () => {
    const none = await openFake("../FakeApp.tsx", { library: true }, { colorScheme });
    await openSettings(none, "Endpoints");
    await take(none, "endpoints-empty");
    const one = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 }, { colorScheme });
    await openSettings(one, "Endpoints");
    await take(one, "endpoints-one");
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 3 }, { colorScheme });
    await openSettings(app, "Endpoints");
    await app.press("role:button[Test] >> nth=0");
    await app.waitFor("text:/replied in/");
    await take(app, "endpoints-several");
    await app.press("role:button[Test] >> nth=2");
    await app.waitFor("text:/refused the request/");
    await take(app, "endpoints-test-failed");
    await app.press("role:button[Delete OpenAI]");
    await take(app, "endpoints-delete");
  }, 120_000);

  test(`the endpoint sheet in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 }, { colorScheme });
    await openSettings(app, "Endpoints");
    await app.press("role:button[Add endpoint…]");
    await take(app, "sheet-empty");
    await app.press("id:endpoint-preset");
    await app.press("role:option[OpenAI]");
    await take(app, "sheet-preset");
    await typeInto(app, "API key", "not-a-real-key");
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/replied in/");
    await take(app, "sheet-passed");
    await app.clear("id:endpoint-url");
    await app.type("id:endpoint-url", REFUSED);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/refused the request/");
    await take(app, "sheet-failed");
    await app.clear("id:endpoint-url");
    await app.type("id:endpoint-url", PLAIN);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/unencrypted/");
    await take(app, "sheet-plain-http");
  }, 120_000);

  test(`the other settings in ${colorScheme}`, async () => {
    const setting = { library: true, endpoints: 2, mcpServer: "/Applications/Current.app/Contents/MacOS/current-mcp" };
    const app = await openFake("../FakeApp.tsx", setting, { colorScheme });
    for (const [section, name] of [["General", "general"], ["MCP server", "mcp"], ["About", "about"]] as const) {
      await openSettings(app, section);
      await app.wait(100);
      await take(app, `settings-${name}`);
    }
    const without = await openFake("../FakeApp.tsx", { library: true }, { colorScheme });
    await openSettings(without, "MCP server");
    await app.wait(100);
    await take(without, "settings-mcp-missing");
  }, 120_000);

  test(`the settings at 880 in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 3, size: small }, { colorScheme });
    await openSettings(app, "Endpoints");
    await take(app, "endpoints-880");
    await app.press("role:button[Edit] >> nth=0");
    await take(app, "sheet-880");
    await app.press("role:button[Cancel]");
    await openSettings(app, "MCP server");
    await take(app, "settings-mcp-880");
  }, 120_000);

  test(`home and the sidebar in ${colorScheme}`, async () => {
    const first = await openFake("../FakeApp.tsx", {}, { colorScheme });
    await first.waitFor("role:button[Load sample space]");
    await take(first, "first-run");
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 }, { colorScheme });
    await app.press("label:Expand Pricing changes");
    await app.press("label:Expand City transit");
    await take(app, "sidebar-statuses");
    await app.rightClick("role:tree >> text:Remove the free tier");
    await app.wait(150);
    await take(app, "context-menu");
    await app.keyboard.press("escape");
    await app.waitFor("role:menuitem[Duplicate]", { state: "gone" });
    await app.rightClick("role:tree >> text:City transit");
    await app.waitFor("role:menuitem[Rename]");
    await app.press("role:menuitem[Rename]");
    await take(app, "rename-in-place");
    await app.keyboard.press("escape");
    await app.keyboard.press("mod+k");
    await app.type("id:search-field", "car");
    await take(app, "search");
  }, 120_000);
}
