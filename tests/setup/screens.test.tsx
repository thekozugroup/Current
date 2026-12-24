/**
 * Pictures of the setup side in both appearances, kept by
 * `nsh test tests/setup/screens.test.tsx --target linux --headless` as `.nsh/shot-setup-*.png`. Without a platform
 * nothing is drawn: then every place of a picture checks that no text leaves the window.
 */
import { expect, open, test, type App } from "nsh/test";
import type { ConfigDraft } from "../../src/api/types";
import { CONTESTED, FINISHED_ELSEWHERE, OPEN_LIST, PLAIN, REFUSED, RUN_ELSEWHERE } from "../fake-core";
import type { Setting } from "../FakeApp";
import { headless } from "../kind";
import { choose, openFake } from "../open-fake";
import type { ResultsSetting } from "../results/FakeResultsApp";
import { SPACE } from "../results/fake-results";
import { outside, shootStill, still } from "../shoot";
import { choice, LIBRARY, libraryDraft, openDraft, refused, typeInto } from "./fill";

const usual = { width: 1180, height: 780 };
const small = { width: 880, height: 560 };
const tall = { width: 1180, height: 2500 };
const high = { width: 1180, height: 1600 };
const large = { width: 1600, height: 1000 };

/** Keeps the window as it stands, light and dark. No page of it may have failed, not even behind a dialog. */
async function take(app: App, name: string, { width } = usual): Promise<void> {
  expect(app.texts().filter((text) => /could not be read|There is no route named/.test(text))).toEqual([]);
  if (headless) {
    expect(outside(app, width)).toEqual([]);
    return;
  }
  for (const scheme of ["dark", "light"] as const) {
    await app.setColorScheme(scheme);
    await shootStill(app, `setup-${name}-${scheme}`);
  }
}

/** Scrolls the form down until `at` is in the window. */
async function scrollTo(app: App, at: string, { height }: { height: number }): Promise<void> {
  // GTK has no place for what is far below the window.
  for (let place = app.layout(at); !place || place.y > height - 200; place = app.layout(at)) {
    await app.scroll("id:setup-form", 1200);
    await still(app);
  }
}

async function newForm(setting: Setting): Promise<App> {
  const app = await openFake("../FakeApp.tsx", { library: true, ...setting });
  await app.waitFor("role:treeitem[Pricing changes]");
  await app.press("id:sidebar-new-simulation");
  await app.waitFor(setting.endpoints ? "text:/^About .* model calls/" : "id:setup-footer >> role:button[Add endpoint…]");
  return app;
}
async function savedForm(config: ConfigDraft, setting: Setting = {}, fontScale = 1): Promise<App> {
  const app = await openFake("../FakeApp.tsx", { endpoints: 2, library: true, drafts: { [LIBRARY]: config }, ...setting }, { fontScale });
  await openDraft(app, LIBRARY);
  return app;
}

test("the form", async () => {
  const app = await newForm({ endpoints: 2 });
  await take(app, "form-empty");
  const filled = await savedForm(libraryDraft);
  await filled.waitUntil(() => filled.count("text:12 people") === 2);
  await take(filled, "form-filled");
}, 120_000);

// The whole form at once, in a window taller than any screen.
test("all of the form", async () => {
  const app = await newForm({ endpoints: 2, size: tall });
  await take(app, "form-empty-whole", tall);
  const filled = await savedForm(libraryDraft, { size: tall });
  await filled.press("role:button[Advanced]");
  await take(filled, "form-filled-whole", tall);
  // The largest text of the settings: the widths of the columns grow with it.
  const large = await savedForm(libraryDraft, { size: tall }, 1.5);
  await take(large, "form-filled-large-text", tall);
  const without = await newForm({ size: tall });
  await take(without, "form-no-endpoint-whole", tall);
  const footer = await newForm({});
  await take(footer, "form-no-endpoint-footer");
}, 120_000);

test("the form's problems", async () => {
  const app = await newForm({ endpoints: 2, size: tall });
  await app.press("role:button[Add segment]");
  await app.press("role:button[Add outcome]");
  await app.press("role:button[Add event]");
  await app.press("role:button[Add factor]");
  await typeInto(app, "Name of factor 1", "Closed day");
  await app.press("id:setup-run");
  await refused(app, "text:/fields need your attention/");
  await take(app, "form-errors-whole", tall);
  const plain = await newForm({ endpoints: 2 });
  await plain.press("id:setup-run");
  await refused(plain, "text:/needs your attention/");
  await take(plain, "form-errors");
}, 120_000);

test("the most the form takes", async () => {
  const names = ["Founders", "Long-time members", "New members", "Staff", "Volunteers", "Students", "Retired", "Families", "Neighbours", "Suppliers", "Former members", "Visitors"];
  const segments = names.map((name, at) => ({
    id: `s${at}`,
    name,
    description: `Who ${name.toLowerCase()} are and what they care about most.`,
    share: at < 4 ? 9 : 8,
  }));
  const events = Array.from({ length: 20 }, (_, at) => ({
    id: `e${at}`,
    round: 1,
    content: `The board publishes letter number ${at + 1}.`,
  }));
  const outcomes = Array.from({ length: 8 }, (_, at) =>
    choice(
      `o${at}`,
      `What will you do in month ${at + 1}?`,
      Array.from({ length: 10 }, (_, option) => `Choice ${option + 1} of month ${at + 1}`),
    ),
  );
  const config = { ...libraryDraft, population: { size: 24, segments }, events, outcomes };
  const app = await savedForm(config, { size: high });
  await app.waitFor("text:/12 segments get fewer/");
  for (const [at, name] of [
    ["label:Description of Visitors", "form-segments-most"],
    ["label:Option 10 of outcome 8", "form-outcomes-most"],
    ["label:What happens in event 20", "form-events-most"],
  ] as const) {
    await scrollTo(app, at, high);
    await take(app, name, high);
  }
}, 300_000);

test("a removed outcome and a focused field", async () => {
  const app = await savedForm(libraryDraft, { size: high });
  await app.press("role:button[Add outcome]");
  await still(app);
  await app.press("label:Remove outcome 1");
  await take(app, "form-removed", high);
  const plain = await newForm({ endpoints: 1 });
  await plain.press("role:button[Suggest segments]");
  await refused(plain, "text:Write the question first.");
  await take(plain, "form-suggest-missing");
  await typeInto(plain, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
  await take(plain, "form-focus");
  await plain.clear("id:setup-size");
  await plain.type("id:setup-size", "30");
  await take(plain, "form-focus-number");
}, 300_000);

test("the form without an endpoint", async () => {
  const app = await newForm({});
  await typeInto(app, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
  await app.press("id:setup-run");
  await refused(app, "text:/needs your attention/");
  await take(app, "form-no-endpoint");
}, 120_000);

test("the estimate's warnings", async () => {
  const app = await newForm({ endpoints: 3 });
  await typeInto(app, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
  await app.press("role:button[Suggest segments]");
  await app.waitFor("label:Name of segment 3");
  await app.clear("id:setup-size");
  await app.type("id:setup-size", "6");
  await app.waitFor("text:/segments get fewer/");
  await take(app, "form-warning");
  await app.press("id:setup-endpoint");
  await choose(app, "role:option[Office server]");
  await take(app, "form-no-model");
  await app.type("id:setup-model-input", "house");
  await choose(app, "text:Use “house”");
  await app.press("role:button[Fetch models]");
  await app.press("role:button[Suggest segments]");
  await app.waitUntil(() => app.count("text:/^The endpoint answered/") === 2);
  await take(app, "form-remote-text");
}, 120_000);

test("a setup to read", async () => {
  const app = await openFake("../FakeApp.tsx", { endpoints: 1, library: true });
  await app.press("label:Expand Pricing changes");
  await app.press("role:treeitem[Raise the monthly plan to $49]");
  await app.press("id:page-menu");
  await choose(app, "role:menuitem[Show Setup]");
  await app.waitFor("role:button[Duplicate]");
  await take(app, "form-read-only");
}, 120_000);

test("running again and what comes late", async () => {
  const run = "Close it at night";
  const setting: ResultsSetting = { runs: [{ name: run, status: "failed", reached: 2 }], endpoints: 1, size: usual };
  // The form's own fake has no results for the page under the dialog.
  const app = await open("../results/FakeResultsApp.tsx", {
    platform: "linux",
    ...usual,
    storage: { "test.setting": JSON.stringify(setting) },
  });
  await app.press(`label:Expand ${SPACE}`);
  await app.press(`role:treeitem[${run}]`);
  await app.waitFor("role:button[Run again…]");
  await app.waitFor("role:tabpanel >> text:/^Support/");
  // By the button: on macOS the program that runs the tests keeps ⌘R to load the app again. The app itself has the shortcut.
  await app.press("role:button[Run again…]");
  await app.waitFor("text:/^About .* model calls/");
  await take(app, "run-again");
  const late = await newForm({ endpoints: 1, delays: { "population/suggest": 4_000 } });
  await typeInto(late, "What do you want to find out?", "Will members renew if the fee goes from $40 to $55?");
  await late.press("role:button[Add segment]");
  await late.press("role:button[Suggest segments]");
  await typeInto(late, "Name of segment 1", "Neighbours");
  await late.waitFor("text:The suggested segments are ready.", { timeout: 20_000 });
  await take(late, "form-suggestions-offered");
}, 120_000);

test("leaving and discarding", async () => {
  const app = await newForm({ endpoints: 1 });
  await typeInto(app, "What do you want to find out?", "Will members renew?");
  await app.press("role:treeitem[Pricing changes]");
  await app.waitFor("role:button[Leave without saving]");
  await take(app, "form-leaving");
  await app.keyboard.press("tab");
  await take(app, "form-leaving-focus");
  const contested = await newForm({ endpoints: 1 });
  await typeInto(contested, "What do you want to find out?", CONTESTED);
  await contested.press("role:button[Save draft]");
  await contested.waitFor(`role:treeitem[${CONTESTED}]`);
  await contested.waitFor("id:setup-question");
  await contested.waitFor("text:Draft saved");
  await take(contested, "form-saved");
  await contested.type("id:setup-question", " fee");
  await contested.press("role:button[Save draft]");
  await contested.waitFor("role:button[Keep changes]");
  await take(contested, "form-conflict");
  for (const [question, choice, name] of [
    [RUN_ELSEWHERE, "Keep changes", "form-conflict-ran"],
    [FINISHED_ELSEWHERE, "Save as copy", "form-conflict-finished"],
  ] as const) {
    const other = await newForm({ endpoints: 1 });
    await typeInto(other, "What do you want to find out?", question);
    await other.press("role:button[Save draft]");
    await other.waitFor(`role:treeitem[${question}]`);
    await other.waitFor("id:setup-question");
    await other.type("id:setup-question", " now");
    await other.press("role:button[Save draft]");
    await other.waitFor(`role:button[${choice}]`);
    await take(other, name);
    if (choice !== "Save as copy") continue;
    await other.press("role:button[Cancel]");
    await other.waitFor("role:alertdialog", { state: "gone" });
    await other.waitFor("role:button[Save as copy]");
    await take(other, "form-save-as-copy");
  }
}, 120_000);

for (const [name, size] of [["880", small], ["1600", large]] as const) {
  test(`the form at ${name}`, async () => {
    const app = await newForm({ endpoints: 2, size });
    await take(app, `form-${name}`, size);
    const filled = await savedForm(libraryDraft, { size });
    await take(filled, `form-filled-${name}`, size);
  }, 120_000);
}

const openSettings = async (app: App, section: string): Promise<void> => {
  await app.press("role:button[Settings]");
  await app.press(`role:tab[${section}]`);
};

test("endpoints", async () => {
  const none = await openFake("../FakeApp.tsx", { library: true });
  await openSettings(none, "Endpoints");
  await take(none, "endpoints-empty");
  const one = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 });
  await openSettings(one, "Endpoints");
  await take(one, "endpoints-one");
  const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 3 });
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

test("the endpoint sheet", async () => {
  const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 });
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
  await app.waitFor("text:The endpoint accepted the key. Now choose a default model.");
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
  await app.waitFor("text:/sent without encryption/");
  await take(app, "sheet-plain-http");
  await app.clear("id:endpoint-url");
  await app.type("id:endpoint-url", OPEN_LIST);
  await app.press("role:button[Test connection]");
  await app.waitFor("text:/^The endpoint replied, but did not check the key/");
  await take(app, "sheet-key-unchecked");
  await app.clear("id:endpoint-key");
  await app.press("role:button[Test connection]");
  await app.waitFor("text:/^The endpoint replied without a key/");
  await take(app, "sheet-no-key");
}, 120_000);

test("a key that only a test with a model checks", async () => {
  // Higher than usual: GTK turns a wheel over the middle of the form, where the field on several lines would keep it.
  const size = { width: usual.width, height: 1000 };
  const app = await openFake("../FakeApp.tsx", { library: true, size });
  await openSettings(app, "Endpoints");
  await app.press("role:button[Add endpoint…]");
  await app.press("id:endpoint-preset");
  await choose(app, "role:option[Custom endpoint]");
  await typeInto(app, "API key", "not-a-real-key");
  await app.type("id:endpoint-url", OPEN_LIST);
  await app.type("id:endpoint-name", "Models");
  await app.press("id:endpoint-save");
  await app.waitFor("role:dialog", { state: "gone" });
  await app.press("role:group[Models] >> role:button[Test]");
  await app.waitFor("text:/did not check the key/");
  await take(app, "endpoints-key-unchecked");
  await app.press("id:sidebar-new-simulation");
  await app.waitFor("text:Not tested yet.");
  await scrollTo(app, "id:setup-endpoint", size);
  await take(app, "form-key-unchecked");
}, 120_000);

test("a saved key held back from a new host", async () => {
  const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 });
  await app.press("role:button[Settings]");
  await app.press("role:tab[Endpoints]");
  await app.press("role:button[Edit…]");
  await app.press("role:dialog >> role:button[Advanced]");
  await still(app);
  await app.clear("id:endpoint-url");
  await app.type("id:endpoint-url", "https://models.example.com/v1");
  await app.press("id:endpoint-save");
  await app.waitFor("id:endpoint-send-saved");
  await take(app, "sheet-held-back");
  await app.clear("id:endpoint-url");
  await app.type("id:endpoint-url", "http://api.openai.com/v1");
  await app.press("id:endpoint-save");
  await app.waitFor("text:/would be sent without encryption/");
  await take(app, "sheet-unencrypted");
}, 120_000);

test("the other settings", async () => {
  const setting = { library: true, endpoints: 2, mcpServer: "/Applications/Current.app/Contents/MacOS/current-mcp" };
  const app = await openFake("../FakeApp.tsx", setting);
  for (const [section, name] of [["General", "general"], ["MCP server", "mcp"], ["About", "about"]] as const) {
    await openSettings(app, section);
    await take(app, `settings-${name}`);
  }
  const without = await openFake("../FakeApp.tsx", { library: true });
  await openSettings(without, "MCP server");
  await take(without, "settings-mcp-missing");
  const flatpak = await openFake("../FakeApp.tsx", { library: true, flatpak: true });
  await openSettings(flatpak, "MCP server");
  await flatpak.waitFor("text:/flatpak run/");
  await take(flatpak, "settings-mcp-flatpak");
  const elsewhere = await openFake("../FakeApp.tsx", { ...setting, dataDir: "/data/My simulations" });
  await openSettings(elsewhere, "MCP server");
  await elsewhere.waitFor("text:/--data-dir/ >> nth=0");
  await take(elsewhere, "settings-mcp-folder");
}, 120_000);

test("the settings at 880", async () => {
  const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 3, size: small });
  await openSettings(app, "Endpoints");
  await take(app, "endpoints-880", small);
  await app.press("role:button[Edit…] >> nth=0");
  await take(app, "sheet-880", small);
  await app.press("role:button[Cancel]");
  await openSettings(app, "MCP server");
  await take(app, "settings-mcp-880", small);
}, 120_000);

test("home and the sidebar", async () => {
  const first = await openFake("../FakeApp.tsx", {});
  await first.waitFor("role:button[Load sample space]");
  await take(first, "first-run");
  const app = await openFake("../FakeApp.tsx", { library: true, endpoints: 1 });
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
