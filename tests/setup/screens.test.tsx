/**
 * Pictures of the setup side in both appearances, kept by
 * `nsh test tests/setup/screens.test.tsx --target linux --headless` as `.nsh/shot-setup-*.png`.
 */
import { test, type App } from "nsh/test";
import { CONTESTED, FINISHED_ELSEWHERE, PLAIN, REFUSED, RUN_ELSEWHERE } from "../fake-core";
import type { Setting } from "../FakeApp";
import { choose, openFake } from "../open-fake";
import { shootStill, still } from "../shoot";
import { fillScenario, refused, typeInto } from "./fill";

const small = { width: 880, height: 560 };
const tall = { width: 1180, height: 2500 };
const large = { width: 1600, height: 1000 };

for (const colorScheme of ["light", "dark"] as const) {
  const take = (app: App, name: string): Promise<void> => shootStill(app, `setup-${name}-${colorScheme}`);
  const newForm = async (setting: Setting): Promise<App> => {
    const app = await openFake("../FakeApp.tsx", setting, { colorScheme });
    await app.waitFor("role:treeitem[Pricing changes]");
    await app.press("id:sidebar-new-simulation");
    await app.waitFor(setting.endpoints ? "text:/^About .* model calls/" : "id:setup-footer >> role:button[Add endpoint…]");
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
    await take(app, "form-filled-whole");
    const without = await newForm({ library: true, size: tall });
    await take(without, "form-no-endpoint-whole");
    const footer = await newForm({ library: true });
    await take(footer, "form-no-endpoint-footer");
  }, 120_000);

  test(`the form's problems in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 2, library: true, size: tall });
    await app.press("role:button[Add segment]");
    await app.press("role:button[Add outcome]");
    await app.press("role:button[Add event]");
    await app.press("role:button[Add factor]");
    await typeInto(app, "Name of factor 1", "Closed day");
    await app.press("id:setup-run");
    await refused(app, "text:/fields need your attention/");
    await take(app, "form-errors-whole");
    const usual = await newForm({ endpoints: 2, library: true });
    await usual.press("id:setup-run");
    await refused(usual, "text:/needs your attention/");
    await take(usual, "form-errors");
  }, 120_000);

  test(`the most the form takes in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 1, library: true, size: { width: 1180, height: 1600 } });
    const add = async (what: string, times: number): Promise<void> => {
      for (let i = 0; i < times; i++) {
        // A warning that comes with the estimate moves the button away from under the press.
        await still(app);
        await app.press(`role:button[Add ${what}]`);
      }
    };
    const segments = ["Founders", "Long-time members", "New members", "Staff", "Volunteers", "Students", "Retired", "Families", "Neighbours", "Suppliers", "Former members", "Visitors"];
    for (const [index, name] of segments.entries()) {
      await add("segment", 1);
      await app.waitFor(`label:Name of segment ${index + 1}`);
      await typeInto(app, `Name of segment ${index + 1}`, name);
      await typeInto(app, `Description of ${name}`, `Who ${name.toLowerCase()} are and what they care about most.`);
    }
    await app.waitFor("text:/12 segments get fewer/");
    await take(app, "form-segments-most");
    for (let i = 1; i <= 20; i++) {
      await add("event", 1);
      await app.waitFor(`label:What happens in event ${i}`);
      await typeInto(app, `What happens in event ${i}`, `The board publishes letter number ${i}.`);
    }
    await take(app, "form-events-most");
  }, 300_000);

  test(`eight outcomes in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 1, library: true, size: { width: 1180, height: 1600 } });
    for (let outcome = 0; outcome < 8; outcome++) {
      await app.press("role:button[Add outcome]");
      for (let i = 0; i < 8; i++) await app.press("role:button[Add option]");
      await app.type(`label:Question to ask >> nth=${outcome}`, `What will you do in month ${outcome + 1}?`);
      for (let option = 1; option <= 10; option++) {
        await app.type(`label:Option ${option} >> nth=${outcome}`, `Choice ${option} of month ${outcome + 1}`);
      }
    }
    await take(app, "form-outcomes-most");
  }, 300_000);

  test(`a removed outcome and a focused field in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 1, library: true, size: { width: 1180, height: 1600 } });
    await fillScenario(app);
    await app.press("role:button[Add outcome]");
    await app.press("label:Remove outcome 1");
    await take(app, "form-removed");
    const usual = await newForm({ endpoints: 1, library: true });
    await usual.press("role:button[Suggest segments]");
    await refused(usual, "text:Write the question first.");
    await take(usual, "form-suggest-missing");
    await typeInto(usual, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
    await take(usual, "form-focus");
    await usual.clear("id:setup-size");
    await usual.type("id:setup-size", "30");
    await take(usual, "form-focus-number");
  }, 300_000);

  test(`the form without an endpoint in ${colorScheme}`, async () => {
    const app = await newForm({ library: true });
    await typeInto(app, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
    await app.press("id:setup-run");
    await refused(app, "text:/needs your attention/");
    await take(app, "form-no-endpoint");
  }, 120_000);

  test(`the estimate's warnings in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 3, library: true });
    await typeInto(app, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
    await app.press("role:button[Suggest segments]");
    await app.waitFor("label:Name of segment 3");
    await app.clear("id:setup-size");
    await app.type("id:setup-size", "6");
    await app.waitFor("text:/segments get fewer/");
    await take(app, "form-warning");
    await app.press("id:setup-endpoint");
    await choose(app, "role:option[Office server]");
    await app.type("id:setup-model-input", "house");
    await choose(app, "text:Use “house”");
    await app.press("role:button[Fetch models]");
    await app.press("role:button[Suggest segments]");
    await app.waitUntil(() => app.count("text:/^The endpoint answered/") === 2);
    await take(app, "form-remote-text");
  }, 120_000);

  test(`a setup to read in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true }, { colorScheme });
    await app.press("label:Expand Pricing changes");
    await app.press("role:treeitem[Raise the monthly plan to $49]");
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Show Setup]");
    await app.waitFor("role:button[Duplicate]");
    await take(app, "form-read-only");
  }, 120_000);

  test(`running again and what comes late in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true }, { colorScheme });
    await app.press("label:Expand City transit");
    await app.press("role:treeitem[Contactless fares only]");
    await app.keyboard.press("mod+r");
    await app.waitFor("text:/^About .* model calls/");
    await take(app, "run-again");
    const late = await newForm({ endpoints: 1, library: true, delays: { "population/suggest": 4_000 } });
    await typeInto(late, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
    await late.press("role:button[Add segment]");
    await late.press("role:button[Suggest segments]");
    await typeInto(late, "Name of segment 1", "Neighbours");
    await late.waitFor("text:The suggested segments are ready.", { timeout: 20_000 });
    await take(late, "form-suggestions-offered");
  }, 120_000);

  test(`leaving and discarding in ${colorScheme}`, async () => {
    const app = await newForm({ endpoints: 1, library: true });
    await typeInto(app, "What do you want to find out?", "Will members renew?");
    await app.press("role:treeitem[Pricing changes]");
    await app.waitFor("role:button[Leave without saving]");
    await take(app, "form-leaving");
    await app.keyboard.press("tab");
    await take(app, "form-leaving-focus");
    const contested = await newForm({ endpoints: 1, library: true });
    await typeInto(contested, "What do you want to find out?", CONTESTED);
    await contested.press("role:button[Save draft]");
    await contested.waitFor(`role:treeitem[${CONTESTED}]`);
    await contested.waitFor("id:setup-question");
    await contested.waitFor("text:Draft saved");
    await take(contested, "form-saved");
    await contested.type("id:setup-question", " fee");
    await contested.press("role:button[Save draft]");
    await contested.waitFor("role:button[Keep mine]");
    await take(contested, "form-conflict");
    for (const [question, choice, name] of [
      [RUN_ELSEWHERE, "Keep mine", "form-conflict-ran"],
      [FINISHED_ELSEWHERE, "Save as copy", "form-conflict-finished"],
    ] as const) {
      const other = await newForm({ endpoints: 1, library: true });
      await typeInto(other, "What do you want to find out?", question);
      await other.press("role:button[Save draft]");
      await other.waitFor(`role:treeitem[${question}]`);
      await other.waitFor("id:setup-question");
      await other.type("id:setup-question", " now");
      await other.press("role:button[Save draft]");
      await other.waitFor(`role:button[${choice}]`);
      await take(other, name);
    }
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
    await app.waitFor("text:/rejected the API key/");
    await take(app, "endpoints-test-failed");
    await app.press("role:button[Delete OpenAI]");
    await app.waitFor("role:alertdialog");
    await take(app, "endpoints-delete");
  }, 120_000);

  test(`the endpoint sheet in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 }, { colorScheme });
    await openSettings(app, "Endpoints");
    await app.press("role:button[Add endpoint…]");
    await take(app, "sheet-empty");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Custom endpoint]");
    await take(app, "sheet-custom");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[OpenAI]");
    await take(app, "sheet-preset");
    await typeInto(app, "API key", "not-a-real-key");
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/replied in/");
    await take(app, "sheet-passed");
    await app.press("role:dialog >> role:button[Advanced]");
    await take(app, "sheet-advanced");
    // The value of a header is hidden as a key is, which only a picture shows.
    await app.press("role:button[Add header]");
    await app.type("label:Name of header 1", "X-Team");
    await app.type("label:Value of header 1", "not-a-real-secret");
    await take(app, "sheet-header");
    await app.press("label:Remove header 1");
    await app.clear("id:endpoint-url");
    await app.type("id:endpoint-url", REFUSED);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/rejected the API key/");
    await take(app, "sheet-failed");
    await app.clear("id:endpoint-url");
    await app.type("id:endpoint-url", PLAIN);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/unencrypted/");
    await take(app, "sheet-plain-http");
  }, 120_000);

  test(`a saved key held back from a new host in ${colorScheme}`, async () => {
    const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 }, { colorScheme });
    await app.press("role:button[Settings]");
    await app.press("role:tab[Endpoints]");
    await app.press("role:button[Edit]");
    await app.press("role:dialog >> role:button[Advanced]");
    await still(app);
    await app.clear("id:endpoint-url");
    await app.type("id:endpoint-url", "https://models.example.com/v1");
    await app.press("id:endpoint-save");
    await app.waitFor("id:endpoint-send-saved");
    await take(app, "sheet-held-back");
  }, 120_000);

  test(`the other settings in ${colorScheme}`, async () => {
    const setting = { library: true, endpoints: 2, mcpServer: "/Applications/Current.app/Contents/MacOS/current-mcp" };
    const app = await openFake("../FakeApp.tsx", setting, { colorScheme });
    for (const [section, name] of [["General", "general"], ["MCP server", "mcp"], ["About", "about"]] as const) {
      await openSettings(app, section);
      await take(app, `settings-${name}`);
    }
    const without = await openFake("../FakeApp.tsx", { library: true }, { colorScheme });
    await openSettings(without, "MCP server");
    await take(without, "settings-mcp-missing");
    const flatpak = await openFake("../FakeApp.tsx", { library: true, flatpak: true }, { colorScheme });
    await openSettings(flatpak, "MCP server");
    await flatpak.waitFor("text:/flatpak run/");
    await take(flatpak, "settings-mcp-flatpak");
    const elsewhere = await openFake("../FakeApp.tsx", { ...setting, dataDir: "/data/My simulations" }, { colorScheme });
    await openSettings(elsewhere, "MCP server");
    await elsewhere.waitFor("text:/--data-dir/ >> nth=0");
    await take(elsewhere, "settings-mcp-folder");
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
    await app.hover("label:/^Failed/");
    await app.waitFor("text:/^The endpoint answered/");
    await take(app, "sidebar-failed");
    await app.hover("role:tree >> text:Remove the free tier");
    await app.rightClick("role:tree >> text:Remove the free tier");
    await take(app, "context-menu");
    await app.keyboard.press("escape");
    await app.waitFor("role:menuitem[Duplicate]", { state: "gone" });
    await app.rightClick("role:tree >> text:City transit");
    await app.waitFor("role:menuitem[Rename]");
    await choose(app, "role:menuitem[Rename]");
    await take(app, "rename-in-place");
    await app.keyboard.press("escape");
    await app.keyboard.press("mod+k");
    await app.type("id:search-field", "car");
    await take(app, "search");
  }, 120_000);
}
