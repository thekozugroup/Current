/** The rules of the setup form and the settings that need no window. */
import { describe, expect, test } from "nsh/test";
import type { ErrorReason, KeySource, ProviderStep, SimulationConfig, SimulationStatus } from "../../src/api/types";
import { aboveModel, fromHere, testMessage } from "../../src/endpoints/testing";
import { foundText, gapsOf, untestedHint, WHICH_MODEL } from "../../src/endpoints/words";
import { clientConfig, serverCommand, shellCommand } from "../../src/pages/settings/mcp";
import { conflictBetween } from "../../src/pages/setup/conflicts";
import { mayCharge } from "../../src/pages/setup/cost";
import { holdsResults } from "../../src/pages/setup/draft";
import { blankForm, configFrom } from "../../src/pages/setup/form";
import { createInOrder } from "../../src/state/answers";
import { failures, fill } from "../engine-sentences";

describe("a change made elsewhere", () => {
  const config = (question: string): SimulationConfig => configFrom({ ...blankForm(), question });
  const usage = { calls: 24, failedCalls: 0, steps: 24, promptTokens: 0, completionTokens: 0, durationMs: 0 };
  const version = (status: SimulationStatus, question = "Before", startedAt: string | null = null) => ({
    headline: null,
    usage,
    name: "One",
    status,
    startedAt,
    config: config(question),
  });
  const mine = config("Mine");

  test("that shows nowhere in the form is none", () => {
    expect(conflictBetween(version("draft"), version("draft"), mine)).toBe(null);
  });
  test("to the setup alone deletes nothing", () => {
    expect(conflictBetween(version("draft"), version("draft", "Theirs"), mine)).toEqual({ change: "edited", deletes: false });
  });
  test("that ran and stopped has results to lose", () => {
    const theirs = version("cancelled", "Before", "2026-01-05T09:00:00Z");
    expect(conflictBetween(version("draft"), theirs, mine)).toEqual({ change: "ran", deletes: true });
  });
  test("whose run got no answer has none to lose", () => {
    const theirs = { ...version("failed", "Before", "2026-01-05T09:00:00Z"), usage: { ...usage, failedCalls: 24 } };
    expect(conflictBetween(version("draft"), theirs, mine)).toEqual({ change: "ran", deletes: false });
  });
  test("that runs or finished fixes the setup", () => {
    for (const status of ["running", "completed"] as const) {
      const theirs = version(status, "Before", "2026-01-05T09:00:00Z");
      expect(conflictBetween(version("draft"), theirs, mine)).toEqual({ change: "fixed", deletes: false });
    }
  });
});

test("answers to a list count in the order they were asked for, failures too", async () => {
  const inOrder = createInOrder();
  const seen: string[] = [];
  const waiting: { answer: (text: string) => void; fail: () => void }[] = [];
  const ask = (): Promise<void> =>
    inOrder(
      () => new Promise<string>((answer, reject) => waiting.push({ answer, fail: () => reject(new Error("No")) })),
      (text) => seen.push(text),
      () => seen.push("failed"),
    );
  const all = [ask(), ask(), ask(), ask()];
  waiting[1]?.answer("second");
  await all[1];
  waiting[0]?.answer("first");
  waiting[3]?.answer("fourth");
  await all[3];
  waiting[2]?.fail();
  await Promise.all(all);
  expect(seen).toEqual(["second", "fourth"]);
});

describe("the MCP server's command", () => {
  const path = "/opt/current-mcp";
  const forFolder = (dataDir: string, flatpak = false) => serverCommand({ path, flatpak, dataDir });

  test("names no folder where the app and the server both look by themselves", () => {
    for (const folder of [
      "/home/me/.local/share/current",
      "/Users/me/Library/Application Support/Current",
      "C:\\Users\\Me\\AppData\\Roaming\\Current\\data",
    ]) {
      expect(forFolder(folder)).toEqual({ command: path });
    }
    const inFlatpak = forFolder("/home/me/.var/app/io.github.thekozugroup.Current/data/current", true);
    expect(inFlatpak.args?.includes("--data-dir")).toBe(false);
  });

  test("names any other, quoted for a shell and plain in a file", () => {
    const server = forFolder("/data/My \"best\" runs");
    expect(server.args).toEqual(["--data-dir", "/data/My \"best\" runs"]);
    expect(shellCommand(server)).toBe('/opt/current-mcp --data-dir "/data/My \\"best\\" runs"');
    expect(JSON.parse(clientConfig(server))).toEqual({ mcpServers: { current: server } });
    // A folder that only ends like the usual one is another one.
    expect(forFolder("/mnt/home/me/.local/share/current").args).toEqual(["--data-dir", "/mnt/home/me/.local/share/current"]);
  });
});

test("a failure that leads to Settings says there what to do, and any other stays as it is", () => {
  const steps = { key: "Check the key above", timeout: "Raise the timeout under Advanced or pick a faster model" };
  const say = (message: string, reason: ErrorReason | null): string => fromHere({ message, reason }, steps);
  expect(say(fill(failures.key, 401), "key_rejected")).toBe("The endpoint rejected the API key (401). Check the key above.");
  expect(say(fill(failures.timeout, 120), "timeout")).toBe("The endpoint did not reply within 120 seconds. Raise the timeout under Advanced or pick a faster model.");
  expect(say(failures.reported, null)).toBe(failures.reported);
  expect(aboveModel({ message: fill(failures.timeout, 120), reason: "timeout" })).toBe(
    "The endpoint did not reply within 120 seconds. Under Model, choose Edit… to raise the timeout or pick a faster model.",
  );
});

test("an endpoint that can be saved as it is says what is still to do", () => {
  const say = (missing: ProviderStep[], keySource: KeySource) => [...gapsOf({ missing, keySource }), untestedHint({ missing })];
  expect(say([], "stored")).toEqual([undefined]);
  expect(say(["model"], "stored")).toEqual(["No default model", undefined]);
  expect(say(["test"], "stored")).toEqual(["Not tested yet", "Not tested yet."]);
  expect(say(["test", "model"], "none")).toEqual(["Not tested yet", "No default model", "Not tested yet."]);
  // A test without a model may pass and leave the key unchecked, so it is not what these ask for.
  for (const source of ["stored", "env"] as const) {
    expect(say(["test", "model"], source)).toEqual(["Choose a model to test the key", "Not tested yet."]);
  }
});

test("a test without a model says what became of the key, and what comes next", () => {
  const passed = { ok: true, model: "", latencyMs: 0, error: null, remoteText: null, warning: null };
  const say = (keyChecked: boolean | null) => testMessage({ ...passed, keyChecked }, "Now choose one");
  expect(say(true)).toEqual({ tone: "success", message: "The endpoint accepted the key. Now choose one." });
  expect(say(false)).toEqual({ tone: "warning", message: "The endpoint replied, but did not check the key. Now choose one, then test again." });
  expect(say(null)).toEqual({ tone: "success", message: "The endpoint replied without a key. Now choose one." });
  expect(foundText(2, false, WHICH_MODEL)).toBe("2 models found. A small, fast one is usually enough and costs less.");
  expect([foundText(1, true), foundText(2, false)]).toEqual(["1 model found.", "2 models found. Choose one."]);
});

test("a run that ended early has something to lose once anything came back", () => {
  const usage = { calls: 3, failedCalls: 3, steps: 1, promptTokens: 0, completionTokens: 0, durationMs: 0 };
  expect(holdsResults({ status: "failed", headline: null, usage })).toBe(false);
  expect(holdsResults({ status: "failed", headline: null, usage: { ...usage, calls: 4 } })).toBe(true);
  expect(holdsResults({ status: "draft", headline: null, usage: { ...usage, calls: 4 } })).toBe(false);
});

test("only an endpoint that someone else runs may charge", () => {
  const at = (baseUrl: string) => mayCharge({ baseUrl });
  expect(mayCharge(null) || at("http://localhost:11434/v1") || at("http://127.0.0.1:8080/v1")).toBe(false);
  expect(at("https://api.example.com/v1") && at("http://192.168.0.4:8080/v1")).toBe(true);
});
