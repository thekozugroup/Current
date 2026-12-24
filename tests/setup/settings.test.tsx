import { describe, expect, test, type App } from "nsh/test";
import { WHICH_MODEL } from "../../src/endpoints/words";
import { OPEN_LIST, PLAIN, REFUSED, REMOTE, USUAL_FOLDER } from "../fake-core";
import type { Setting } from "../FakeApp";
import { headlessTest, windowTest } from "../kind";
import { choose, openFake } from "../open-fake";
import { still } from "../shoot";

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
  await choose(app, "role:option[Custom endpoint]");
};

/** Whether two pictures are the same, dot for dot. */
const alike = (a: Uint8Array, b: Uint8Array): boolean => a.length === b.length && a.every((byte, at) => byte === b[at]);

describe("endpoints", () => {
  test("adds one from a preset, tests it and lists it", async () => {
    const app = await settings("Endpoints");
    expect(app.shows("text:No endpoints yet. Add one to run a simulation.")).toBe(true);
    await app.press("role:button[Add endpoint…]");
    // There is nothing to test before a service is chosen.
    expect(app.shows("role:button[Test connection]")).toBe(false);
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Anthropic]");
    // What the preset knows waits in Advanced.
    expect(app.shows("id:endpoint-url")).toBe(false);
    expect(app.shows("id:endpoint-name")).toBe(false);
    await app.press("role:dialog >> role:button[Advanced]");
    expect(app.value("id:endpoint-name")).toBe("Anthropic");
    expect(app.value("id:endpoint-url")).toBe("https://api.anthropic.com");
    expect(app.accessibility("role:dialog >> role:button[Anthropic]")?.pressed).toBe("true");
    await app.press("role:link[Get a key from Anthropic]");
    expect(app.openedUrls()).toEqual(["https://platform.claude.com/settings/keys"]);
    await app.type("id:endpoint-key", KEY);
    // Without a model the test asks for the list of them, and chooses none.
    await app.press("role:button[Test connection]");
    await app.waitFor("text:The endpoint accepted the key. Now choose a default model.");
    expect(app.value("id:endpoint-model-input")).toBe("");
    expect(app.shows(`text:${WHICH_MODEL}`)).toBe(true);
    const asked = JSON.parse(app.storage()["test.asked"] ?? "{}") as Record<string, number>;
    expect([asked["providers/models"], asked["providers/test"]]).toEqual([1, 1]);
    await app.press("id:endpoint-model");
    await choose(app, "role:option[gpt-5-mini]");
    expect(app.shows(`text:${WHICH_MODEL}`)).toBe(false);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:gpt-5-mini replied in 640 ms.");
    await app.press("id:endpoint-save");
    await app.waitFor("text:Key saved");
    expect(app.shows("text:api.anthropic.com · gpt-5-mini")).toBe(true);
    // The key is in no text and no field once it is saved.
    await app.press("role:button[Edit…]");
    expect(app.value("id:endpoint-key")).toBe("");
    expect(app.texts().some((text) => text.includes(KEY))).toBe(false);
  });

  test("says why an endpoint cannot be saved, at the field", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await app.press("id:endpoint-save");
    await app.waitFor("text:Enter a full URL, for example https://api.example.com/v1.");
    await app.type("id:endpoint-url", "https://models.example.com/v1");
    expect(app.shows("text:/^Enter a full URL/")).toBe(false);
    await app.press("id:endpoint-save");
    await app.waitFor("text:Enter a name.");
  });

  test("shows a refused key and an address without encryption", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await app.type("id:endpoint-name", "Office");
    await app.type("id:endpoint-key", KEY);
    await setAddress(app, REFUSED);
    await app.press("role:button[Test connection]");
    // The key is in this sheet, so the advice does not lead to Settings.
    await app.waitFor("text:The endpoint rejected the API key (401). Check the key above.");
    // The endpoint's own words stand apart from the app's.
    expect(app.shows(`text:The endpoint answered: “${REMOTE}”`)).toBe(true);
    await setAddress(app, PLAIN);
    expect(app.shows("text:/The endpoint answered/")).toBe(false);
    expect(app.shows("text:/rejected the API key/")).toBe(false);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:The key is sent without encryption to models.example.com.");
    await app.press("id:endpoint-save");
    await app.waitFor("role:list[Endpoints]");
    expect(app.shows("role:list[Endpoints] >> text:/without encryption/")).toBe(true);
  });

  test("keeps a saved key unless told to remove it", async () => {
    const app = await settings("Endpoints", { endpoints: 1 });
    await app.press("role:button[Edit…]");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.type("id:endpoint-name", " work");
    await app.press("id:endpoint-save");
    await app.waitFor("text:OpenAI work");
    expect(app.shows("text:Key saved")).toBe(true);
    await app.press("role:button[Edit…]");
    await app.press("role:button[Remove saved key]");
    await app.waitFor("text:The saved key is removed when you save.");
    // The button is gone, and the field it was under has the focus.
    await still(app);
    await app.keyboard.press("x");
    await app.waitUntil(() => app.value("id:endpoint-key") === "x");
    await app.clear("id:endpoint-key");
    await app.press("id:endpoint-save");
    await app.waitFor("text:No key · Not tested yet");
  });

  test("tests from the list and deletes after asking", async () => {
    const app = await settings("Endpoints", { endpoints: 3 });
    await app.press("role:group[Office server] >> role:button[Test]");
    await app.waitFor("role:group[Office server] >> text:/rejected the API key.*Choose Edit… to check the key\\.$/");
    expect(app.shows(`role:group[Office server] >> text:The endpoint answered: “${REMOTE}”`)).toBe(true);
    // The result says more than that it is not tested.
    expect(app.shows("text:No key, $OFFICE_KEY is not set · No default model")).toBe(true);
    await app.press("role:button[Delete Office server]");
    expect(app.shows("text:Drafts that use it need another endpoint. This cannot be undone.")).toBe(true);
    await app.press("role:button[Delete endpoint]");
    await app.waitFor("role:group[Office server]", { state: "gone" });
    await app.press("role:button[Delete OpenAI]");
    const withKey = "Its saved key is deleted too, and drafts that use it need another endpoint. This cannot be undone.";
    expect(app.shows(`text:${withKey}`)).toBe(true);
  });

  test("shows a custom endpoint's address, and a local service's key only in Advanced", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    expect(app.shows("id:endpoint-url")).toBe(true);
    expect(app.shows("id:endpoint-key")).toBe(true);
    expect(app.shows("id:endpoint-env")).toBe(false);
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[Ollama (on this computer)]");
    expect(app.shows("id:endpoint-url")).toBe(false);
    expect(app.shows("id:endpoint-key")).toBe(false);
    await app.press("role:dialog >> role:button[Advanced]");
    expect(app.shows("id:endpoint-key")).toBe(true);
    expect(app.shows("id:endpoint-env")).toBe(true);
  });

  test("puts the cursor in the first field to fill in once a service is chosen", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await still(app);
    await app.keyboard.press("h");
    expect(app.value("id:endpoint-url")).toBe("h");
    await app.press("role:dialog >> role:button[Cancel]");
    await app.waitFor("role:dialog", { state: "gone" });
    await app.press("role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[OpenAI]");
    await still(app);
    await app.keyboard.press("k");
    expect(app.value("id:endpoint-key")).toBe("k");
  });

  const moveTo = async (address: string): Promise<App> => {
    const app = await settings("Endpoints", { endpoints: 1 });
    await app.press("role:button[Edit…]");
    await app.press("role:dialog >> role:button[Advanced]");
    await setAddress(app, address);
    return app;
  };

  test("holds a saved key back from a new host until the key is entered again", async () => {
    const app = await moveTo("https://new.example.com:8080/v1");
    await app.press("id:endpoint-save");
    await app.waitFor("text:/^The saved key belongs to api.openai.com. Enter the key for new.example.com:8080/");
    expect(app.accessibility("id:endpoint-url")?.description).toContain("The saved key belongs to");
    await app.type("id:endpoint-key", KEY);
    expect(app.shows("text:/^The saved key belongs to/")).toBe(false);
    expect(app.shows("id:endpoint-send-saved")).toBe(false);
    await app.press("id:endpoint-save");
    await app.waitFor("text:/new.example.com:8080/");
    await app.waitFor("role:dialog", { state: "gone" });
  });

  test("names saved header values as what is held back, alone and with a key", async () => {
    for (const [endpoint, thing] of [["Office server", "headers"], ["OpenAI", "key and headers"]] as const) {
      const app = await settings("Endpoints", { endpoints: 3 });
      const edit = async (): Promise<void> => {
        await app.press(`role:group[${endpoint}] >> role:button[Edit…]`);
        await app.waitFor("role:dialog >> role:button[Advanced]");
        if (!app.shows("id:endpoint-env")) await app.press("role:dialog >> role:button[Advanced]");
        await app.waitFor("id:endpoint-env");
        await still(app);
      };
      await edit();
      await app.press("role:button[Add header]");
      await app.type("label:Name of header 1", "X-Team");
      await app.type("label:Value of header 1", KEY);
      await app.press("id:endpoint-save");
      await app.waitFor("role:dialog", { state: "gone" });
      await edit();
      await setAddress(app, "https://new.example.com/v1");
      await app.press("id:endpoint-save");
      await app.waitFor(`role:button[Send saved ${thing} to new.example.com]`);
      expect(app.shows(`text:Send saved ${thing} there`)).toBe(true);
      // A new value for the header leaves only what is still held back.
      await app.type("label:Value of header 1", KEY);
      expect(app.shows("id:endpoint-send-saved")).toBe(false);
      await app.press("id:endpoint-save");
      if (thing === "headers") await app.waitFor("role:dialog", { state: "gone" });
      else await app.waitFor("role:button[Send saved key to new.example.com]");
    }
  }, 120_000);

  test("sends a saved key to a new host once that is confirmed, and to no other", async () => {
    const app = await moveTo("https://new.example.com/v1");
    await app.press("role:button[Test connection]");
    await app.waitFor("id:endpoint-send-saved");
    expect(app.accessibility("id:endpoint-send-saved")?.label).toBe("Send saved key to new.example.com");
    await still(app);
    await app.press("id:endpoint-send-saved");
    // It goes on with the test that was refused.
    await app.waitFor("text:gpt-5-mini replied in 640 ms.");
    expect(app.shows("id:endpoint-send-saved")).toBe(false);
    // The button is gone, and the field it was under has the focus.
    await still(app);
    await app.keyboard.press("x");
    await app.waitUntil(() => app.value("id:endpoint-url")!.length > "https://new.example.com/v1".length);
    await setAddress(app, "https://other.example.com/v1");
    await app.press("id:endpoint-save");
    await app.waitFor("text:/Enter the key for other.example.com/");
    await setAddress(app, "https://new.example.com/v1");
    expect(app.shows("id:endpoint-send-saved")).toBe(false);
    // The test was confirmed for this host, so saving does not ask again.
    await app.press("id:endpoint-save");
    await app.waitFor("role:dialog", { state: "gone" });
    await app.waitFor("text:/new.example.com/");
    expect(app.shows("text:Key saved")).toBe(true);
  });

  test("asks before a saved key goes to the same host without encryption, whatever would send it", async () => {
    for (const act of ["role:button[Test connection]", "role:button[Fetch models]", "id:endpoint-save"]) {
      const app = await moveTo("http://api.openai.com/v1");
      await app.press(act);
      await app.waitFor("text:/^At http:\\/\\/api.openai.com, the saved key would be sent without encryption/");
      expect(app.shows("text:Send saved key without encryption")).toBe(true);
      expect(app.accessibility("id:endpoint-send-saved")?.label).toBe("Send saved key to api.openai.com without encryption");
      // Encrypted again, it asks nothing more.
      await setAddress(app, "https://api.openai.com/v1");
      expect(app.shows("id:endpoint-send-saved")).toBe(false);
      await setAddress(app, "http://api.openai.com/v1");
      await app.press(act);
      await app.waitFor("id:endpoint-send-saved");
      await still(app);
      await app.press("id:endpoint-send-saved");
      if (act === "id:endpoint-save") {
        await app.waitFor("role:dialog", { state: "gone" });
      } else {
        await app.waitFor("id:endpoint-send-saved", { state: "gone" });
        await app.waitFor(act === "role:button[Fetch models]" ? "text:/models? found/" : "text:gpt-5-mini replied in 640 ms.");
      }
    }
  }, 120_000);

  test("refuses a pasted key where it was typed, without repeating it", async () => {
    const app = await settings("Endpoints");
    const pasted = "sk-not-a-real-key";
    const echoed = (): boolean => app.texts().some((text) => text.includes(pasted));
    await addCustom(app);
    await setAddress(app, "https://models.example.com/v1");
    await app.type("id:endpoint-name", pasted);
    await app.press("id:endpoint-save");
    await app.waitFor("text:/^This looks like a key, not a name/");
    expect(app.accessibility("id:endpoint-name")?.description).toContain("looks like a key, not a name");
    expect(echoed()).toBe(false);
    await app.clear("id:endpoint-name");
    await app.type("id:endpoint-name", "Models");

    await app.press("role:dialog >> role:button[Advanced]");
    await app.type("id:endpoint-env", pasted);
    await app.press("id:endpoint-save");
    await app.waitFor("text:/^This looks like a key, not the name of a variable/");
    expect(app.accessibility("id:endpoint-env")?.description).toContain("not the name of a variable");
    await app.clear("id:endpoint-env");

    await app.press("role:button[Add header]");
    await app.type("label:Name of header 1", pasted);
    await app.press("id:endpoint-save");
    await app.waitFor("text:/^The name of a header looks like a key/");
    expect(echoed()).toBe(false);
    await app.press("label:Remove header 1");
    expect(app.shows("text:/^The name of a header looks like a key/")).toBe(false);

    // What may be a key is saved, and the list and the sheet say so.
    await app.type("id:endpoint-model-input", "0123456789abcdef0123456789abcdef");
    await choose(app, "text:Use “0123456789abcdef0123456789abcdef”");
    await app.press("id:endpoint-save");
    await app.waitFor("role:group[Models] >> text:/^Something in a model name looks like a key/");
    await app.press("role:button[Edit…]");
    await app.waitFor("role:dialog >> text:/^Something in a model name looks like a key/");
  }, 120_000);

  test("opens Advanced for a problem inside it", async () => {
    const app = await settings("Endpoints");
    await app.press("role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[OpenAI]");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.clear("id:endpoint-url");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.waitFor("id:endpoint-url", { state: "gone" });
    await app.press("id:endpoint-save");
    await app.waitFor("text:Enter a full URL, for example https://api.example.com/v1.");
  });

  test("opens Advanced for a problem with the name of a known service", async () => {
    const app = await settings("Endpoints");
    await app.press("role:button[Add endpoint…]");
    await app.press("id:endpoint-preset");
    await choose(app, "role:option[OpenAI]");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.clear("id:endpoint-name");
    await app.press("role:dialog >> role:button[Advanced]");
    await app.waitFor("id:endpoint-name", { state: "gone" });
    await app.press("id:endpoint-save");
    await app.waitFor("text:Enter a name.");
    expect(app.accessibility("id:endpoint-name")?.description).toBe("Enter a name.");
  });

  test("says what to leave out of an address by its format, and the format only of an endpoint of one's own", async () => {
    const app = await settings("Endpoints", { endpoints: 3 });
    expect(app.shows("role:group[OpenAI] >> text:/OpenAI-compatible/")).toBe(false);
    await app.waitFor("role:group[Office server] >> text:/^OpenAI-compatible · /");
    await addCustom(app);
    expect(app.shows("text:Leave out /chat/completions.")).toBe(true);
    await app.press("role:dialog >> role:button[Anthropic]");
    expect(app.shows("text:Leave out /v1/messages.")).toBe(true);
  });

  test("shows an endpoint with an address of its own in full, and a known service in short", async () => {
    const app = await settings("Endpoints", { endpoints: 3 });
    await app.press("role:group[OpenAI] >> role:button[Edit…]");
    await app.waitFor("id:endpoint-key");
    expect(app.shows("id:endpoint-url")).toBe(false);
    expect(app.shows("id:endpoint-name")).toBe(false);
    await app.press("role:button[Cancel]");
    await app.press("role:group[Office server] >> role:button[Edit…]");
    await app.waitFor("id:endpoint-url");
  });

  test("an answer about an address that was changed since is not shown", async () => {
    const app = await settings("Endpoints", { delays: { "providers/test": 300 } });
    await addCustom(app);
    await setAddress(app, REFUSED);
    await app.press("role:button[Test connection]");
    await setAddress(app, "https://models.example.com/v1");
    // The next test can start at once, and only its answer counts.
    await app.press("role:button[Test connection]");
    await app.waitFor("text:/^The endpoint replied without a key/");
    expect(app.shows("text:/rejected the API key/")).toBe(false);
  });

  test("a save that ends after its sheet was closed leaves the next sheet open", async () => {
    const app = await settings("Endpoints", { delays: { "providers/create": 4_000 } });
    await addCustom(app);
    await app.type("id:endpoint-name", "Slow");
    await setAddress(app, "https://models.example.com/v1");
    await app.press("id:endpoint-save");
    await app.press("role:button[Cancel]");
    await app.press("role:button[Add endpoint…]");
    await app.waitFor("role:group[Slow]", { timeout: 20_000 });
    expect(app.shows("id:endpoint-preset")).toBe(true);
  });

  test("tests from the list what has no model, and says where to choose one", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await app.type("id:endpoint-name", "Models");
    await setAddress(app, "https://models.example.com/v1");
    await app.press("id:endpoint-save");
    await app.waitFor("role:group[Models] >> text:No key · Not tested yet · No default model");
    await app.press("role:group[Models] >> role:button[Test]");
    await app.waitFor("text:The endpoint replied without a key. Choose Edit… to set a default model.");
    // It has passed now.
    await app.waitFor("role:group[Models] >> text:No key · No default model");
  });

  test("says when a test without a model leaves the key unchecked, and tells it from one that has passed", async () => {
    const app = await settings("Endpoints");
    const edit = async (): Promise<void> => {
      await app.press("role:group[Models] >> role:button[Edit…]");
      await app.waitFor("id:endpoint-url");
      await still(app);
    };
    const save = async (): Promise<void> => {
      await app.press("id:endpoint-save");
      await app.waitFor("role:dialog", { state: "gone" });
    };
    await addCustom(app);
    await app.type("id:endpoint-name", "Models");
    await app.type("id:endpoint-key", KEY);
    await setAddress(app, OPEN_LIST);
    await app.press("role:button[Test connection]");
    await app.waitFor("text:The endpoint replied, but did not check the key. Now choose a default model, then test again.");
    await save();
    // The same test again would settle nothing, and the row does not ask for it.
    await app.waitFor("role:group[Models] >> text:Key saved · Choose a model to test the key");
    await app.press("role:group[Models] >> role:button[Test]");
    await app.waitFor("text:The endpoint replied, but did not check the key. Choose Edit… to set a default model, then test again.");
    expect(app.shows("role:group[Models] >> text:Key saved · Choose a model to test the key")).toBe(true);
    await edit();
    await app.press("role:button[Fetch models]");
    await app.waitFor("text:/models found/");
    await app.press("id:endpoint-model");
    await choose(app, "role:option[gpt-5-mini]");
    await save();
    await app.waitFor("role:group[Models] >> text:Key saved · Not tested yet");
    await edit();
    await app.press("role:button[Test connection]");
    await app.waitFor("text:gpt-5-mini replied in 640 ms.");
    await app.press("role:dialog >> role:button[Cancel]");
    await app.waitFor("role:group[Models] >> text:Key saved");
    // Another key has to pass on its own.
    await edit();
    await app.type("id:endpoint-key", `another-${KEY}`);
    await save();
    await app.waitFor("role:group[Models] >> text:Key saved · Not tested yet");
  }, 60_000);

  test("says when the endpoints cannot be read, and shows them on another try", async () => {
    const message = "The data could not be read";
    const app = await settings("Endpoints", { endpoints: 1, failing: { "providers/list": Array<string>(2).fill(message) } });
    await app.waitFor(`text:${message}`);
    expect(app.shows("text:/^No endpoints yet/")).toBe(false);
    await app.press("role:button[Try again]");
    await app.waitFor("role:group[OpenAI]");
    expect(app.shows(`text:${message}`)).toBe(false);
    // The button is gone, and what is always there has the focus.
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("id:endpoint-preset");
  });

  test("does not say that there are none while they are read", async () => {
    const app = await settings("Endpoints", { endpoints: 1, delays: { "providers/list": 1_000 } });
    expect(app.shows("text:/^No endpoints yet/")).toBe(false);
    await app.waitFor("role:group[OpenAI]");
  });

  // Only a picture tells dots from letters, so without a platform there is nothing to compare.
  windowTest("hides a key and the value of a header, but not the header’s name", async () => {
    // High enough to show the whole sheet, as what is out of view changes no picture.
    const app = await settings("Endpoints", { size: { width: 1180, height: 1100 } });
    await addCustom(app);
    await app.press("role:dialog >> role:button[Advanced]");
    await app.press("role:button[Add header]");
    /** The sheet with `text` in the fields, and the keyboard focus elsewhere. */
    const picture = async (text: string, ...fields: string[]): Promise<Uint8Array> => {
      for (const field of fields) {
        await app.clear(field);
        await app.type(field, text);
      }
      await app.press("label:OpenAI-compatible");
      await still(app);
      return app.screenshot();
    };
    const [name, ...hidden] = ["label:Name of header 1", "label:Value of header 1", "id:endpoint-key"] as const;
    const narrow = await picture("iiiiii", name, ...hidden);
    expect(alike(narrow, await picture("WWWWWW", ...hidden))).toBe(true);
    expect(alike(narrow, await picture("WWWWWW", name))).toBe(false);
  });

  test("a header that is removed leaves the keyboard focus on its neighbour, the last one on the button that adds one", async () => {
    const app = await settings("Endpoints");
    await addCustom(app);
    await app.press("role:dialog >> role:button[Advanced]");
    await app.press("role:button[Add header]");
    await app.press("role:button[Add header]");
    await app.press("label:Remove header 2");
    await still(app);
    await app.keyboard.press("x");
    expect(app.value("label:Name of header 1")).toBe("x");
    await app.press("label:Remove header 1");
    await still(app);
    await app.keyboard.press("enter");
    await app.waitFor("label:Name of header 1");
  });

  test("a press outside keeps the sheet, which may hold a pasted key, and closes a question", async () => {
    const app = await settings("Endpoints", { endpoints: 1 });
    const pressOutside = () => app.press("id:backdrop", { position: { x: 20, y: 20 } });
    await app.press("role:button[Add endpoint…]");
    await still(app);
    await pressOutside();
    await still(app);
    expect(app.shows("id:endpoint-preset")).toBe(true);
    await app.keyboard.press("escape");
    await app.waitFor("id:endpoint-preset", { state: "gone" });
    await app.press("label:Delete OpenAI");
    await still(app);
    await pressOutside();
    await app.waitFor("role:alertdialog", { state: "gone" });
  });

  test("deleting one leaves the keyboard focus on its neighbour, the last one on the button that adds one", async () => {
    const app = await settings("Endpoints", { endpoints: 2 });
    const drop = async (name: string): Promise<void> => {
      await app.press(`role:button[Delete ${name}]`);
      await app.press("role:button[Delete endpoint]");
      await app.waitFor(`role:group[${name}]`, { state: "gone" });
      await still(app);
      await app.keyboard.press("enter");
    };
    await drop("OpenAI");
    await app.waitFor("role:header[Edit Ollama]");
    await app.keyboard.press("escape");
    await app.waitFor("role:header[Edit Ollama]", { state: "gone" });
    await drop("Ollama");
    await app.waitFor("id:endpoint-preset");
  });

  test("Escape closes the sheet", async () => {
    const app = await settings("Endpoints");
    await app.press("role:button[Add endpoint…]");
    await app.keyboard.press("escape");
    await app.waitFor("id:endpoint-preset", { state: "gone" });
  });
});

/** Copies the text of a section of the MCP page, by the name a screen reader gives its button. */
const copy = (app: App, what: string): Promise<void> => app.press(`role:button[Copy the ${what}]`);

describe("the other sections", () => {
  test("change the appearance and show the data folder", async () => {
    const app = await settings("General");
    await app.press("label:Dark");
    expect(app.storage().appearance).toBe('"dark"');
    await app.waitUntil(() => app.texts().includes(USUAL_FOLDER));
    await app.press("role:button[Copy path]");
    expect(app.clipboard()).toBe(USUAL_FOLDER);
    expect(app.shows("role:button[Copied]")).toBe(true);
    expect(app.shows("role:status[Copied to the clipboard]")).toBe(true);
    await app.press("role:button[Show in file manager]");
    expect(app.storage()["test.shown"]).toBe(USUAL_FOLDER);
  });

  test("say that a text was copied for long enough to read it", async () => {
    const app = await openFake("../FakeApp.tsx", { library: true }, { clock: {} });
    await app.press("role:button[Settings]");
    await app.press("role:tab[General]");
    await app.press("role:button[Copy path]");
    await app.waitFor("role:button[Copied]");
    await app.clock!.runFor(4_500);
    expect(app.shows("role:button[Copied]")).toBe(true);
    await app.clock!.runFor(1_000);
    await app.waitFor("role:button[Copy path]");
  });

  test("give the MCP server's configuration with its path", async () => {
    const path = "/Applications/My Apps/current-mcp";
    const app = await settings("MCP server", { mcpServer: path });
    await app.waitFor(`text:codex mcp add current -- "${path}"`);
    await copy(app, "command for Claude Code");
    expect(app.clipboard()).toBe(`claude mcp add --transport stdio current -- "${path}"`);
    await copy(app, "command for Codex");
    expect(app.clipboard()).toBe(`codex mcp add current -- "${path}"`);
    await copy(app, "configuration for Claude Desktop");
    expect(JSON.parse(app.clipboard() ?? "")).toEqual({ mcpServers: { current: { command: path } } });
    // For someone whose file has other servers already.
    expect(app.shows("text:If the file has “mcpServers”, add only “current” inside it.")).toBe(true);
    expect(app.shows("text:/but not add or change them\\.$/")).toBe(true);
  });

  test("start the MCP server through Flatpak when the app is one", async () => {
    // Its path is one of the sandbox, which no other program can run.
    const app = await settings("MCP server", { flatpak: true, mcpServer: "/app/bin/current-mcp" });
    const args = ["run", "--command=current-mcp", "io.github.thekozugroup.Current"];
    const command = `flatpak ${args.join(" ")}`;
    await app.waitFor("text:/^codex mcp add/");
    expect(app.shows("text:Any other agent: add a local (stdio) server with the command and args above.")).toBe(true);
    await copy(app, "command for Claude Code");
    expect(app.clipboard()).toBe(`claude mcp add --transport stdio current -- ${command}`);
    await copy(app, "command for Codex");
    expect(app.clipboard()).toBe(`codex mcp add current -- ${command}`);
    await copy(app, "configuration for Claude Desktop");
    expect(JSON.parse(app.clipboard() ?? "")).toEqual({ mcpServers: { current: { command: "flatpak", args } } });
    expect(app.texts().some((text) => text.includes("/app/bin"))).toBe(false);
  });

  test("give the MCP server the app's data folder when that is not the usual one", async () => {
    const [path, folder] = ["/opt/current-mcp", "/data/My simulations"];
    const app = await settings("MCP server", { mcpServer: path, dataDir: folder });
    await app.waitFor(`text:claude mcp add --transport stdio current -- ${path} --data-dir "${folder}"`);
    await copy(app, "configuration for Claude Desktop");
    const args = ["--data-dir", folder];
    expect(JSON.parse(app.clipboard() ?? "")).toEqual({ mcpServers: { current: { command: path, args } } });
  });

  test("say how to build the MCP server when it is missing", async () => {
    const app = await settings("MCP server");
    await app.waitFor("text:cargo build --release -p current-mcp");
    await app.waitFor("text:Then use the path of target/release/current-mcp below.");
    await copy(app, "build command");
    expect(app.clipboard()).toBe("cargo build --release -p current-mcp");
  });

  // A platform's own app is on that platform and no other.
  headlessTest("name the folder's button as the system does", async () => {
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

  test("open the page of all versions when asked, and look for none by themselves", async () => {
    const app = await settings("About");
    await app.waitFor("text:Version 0.1.0");
    const asked = app.storage()["test.asked"];
    expect(app.openedUrls()).toEqual([]);
    await app.press("role:link[See all versions]");
    expect(app.openedUrls()).toEqual(["https://github.com/thekozugroup/Current/releases"]);
    expect(app.requests()).toEqual([]);
    expect(app.storage()["test.asked"]).toBe(asked);
  });
});
