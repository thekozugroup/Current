/** The rules of the setup form and the settings that need no window. */
import { describe, expect, test } from "nsh/test";
import type { ErrorReason, SimulationConfig, SimulationStatus } from "../../src/api/types";
import { fromHere } from "../../src/pages/settings/endpoints";
import { clientConfig, serverCommand, shellCommand } from "../../src/pages/settings/mcp";
import { conflictBetween } from "../../src/pages/setup/conflicts";
import { mayCharge } from "../../src/pages/setup/cost";
import { blankForm, configFrom } from "../../src/pages/setup/form";
import { createInOrder } from "../../src/state/answers";
import { failures, fill } from "../engine-sentences";

describe("a change made elsewhere", () => {
  const config = (question: string): SimulationConfig => configFrom({ ...blankForm(), question });
  const version = (status: SimulationStatus, question = "Before", startedAt: string | null = null) => ({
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
  const steps = { key: "Check the key above", timeout: "Raise the timeout under Advanced" };
  const say = (message: string, reason: ErrorReason | null): string => fromHere({ tone: "danger", message, reason }, steps).message;
  expect(say(fill(failures.key, 401), "key_rejected")).toBe("The endpoint rejected the API key (401). Check the key above.");
  expect(say(fill(failures.timeout, 120), "timeout")).toBe("The endpoint did not reply within 120 seconds. Raise the timeout under Advanced or pick a faster model.");
  expect(say("The endpoint reported an error.", null)).toBe("The endpoint reported an error.");
});

test("only an endpoint that someone else runs may charge", () => {
  const at = (baseUrl: string) => mayCharge({ baseUrl });
  expect(mayCharge(null) || at("http://localhost:11434/v1") || at("http://127.0.0.1:8080/v1")).toBe(false);
  expect(at("https://api.example.com/v1") && at("http://192.168.0.4:8080/v1")).toBe(true);
});
