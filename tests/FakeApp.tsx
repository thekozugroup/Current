/**
 * The app on `fake-core.ts`, for the tests of the interface. What the core holds at the start comes from the
 * test, as JSON in the app's storage: see `openFake`.
 */
import { mount, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { useTransport } from "../src/api/client";
import { type News, useNative } from "../src/api/native";
import type { Simulation, SimulationStatus } from "../src/api/types";
import { App } from "../src/shell/App";
import { titleBarOptions } from "../src/shell/window";
import { fakeCore, type Scenario } from "./fake-core";
import { type Runs, withLibrary } from "./fake-library";

/** What a test asks for. The size counts with `--target`, where the window does not follow the test's own. */
export interface Setting extends Scenario {
  size?: { width: number; height: number };
  /** Where the MCP server is, `null` for a copy of the app without one. */
  mcpServer?: string | null;
  /** The app runs as its Flatpak. */
  flatpak?: boolean;
  /** The system tells its text size, or not as macOS. Without it, as the platform does. */
  tellsTextSize?: boolean;
  /** What each of these routes fails with, one message for each time, before it answers. */
  failing?: Record<string, string[]>;
  /** How every run that is going ends, from this reading of the simulations on. */
  ending?: { at: number; status: "completed" | "failed" };
  /** Whose the runs are that go on, and which do not stop in time. */
  runs?: Runs;
  /** What simulations of a status say instead of what the fake core says. */
  instead?: { [S in SimulationStatus]?: Partial<Pick<Simulation, "endUnsaved" | "error" | "usage">> };
  /** The name of the only simulation that says it, in the lists. Without it, all of that status do. */
  insteadOf?: string;
  /** From which reading of a run's progress on they say it. Without it, from the start. */
  insteadFrom?: number;
}

const text = await Storage.getItem("test.setting");
const { size, failing = {}, ending, instead, insteadOf, insteadFrom = 0, runs, tellsTextSize, mcpServer = null, flatpak = false, ...scenario } = JSON.parse(text ?? "{}") as Setting;
const saved: string[] = [];
const told: News[] = [];
const core = fakeCore(scenario);
/** An answer of the core with what the test wants said `instead`. */
const corrected = (answer: string): string =>
  JSON.stringify(JSON.parse(answer), (_, value) => (typeof value?.status === "string" && (insteadOf === undefined || value.name === insteadOf) ? { ...value, ...instead?.[value.status as SimulationStatus] } : value));
/** How often the app asked for each route. */
const asked: Record<string, number> = {};
useTransport(withLibrary((route, body) => {
  asked[route] = (asked[route] ?? 0) + 1;
  void Storage.setItem("test.asked", JSON.stringify(asked));
  const message = failing[route]?.shift();
  if (message) return Promise.reject(new Error(JSON.stringify({ code: "internal", message, fields: [], remoteText: null })));
  // The fake core has no results. This is what the core says before the first answers, and it brings up the page of the run.
  if (instead && route === "simulations/results") return Promise.resolve("null");
  const answer = instead && (asked["simulations/progress"] ?? 0) >= insteadFrom ? core(route, body).then(corrected) : core(route, body);
  if (route !== "simulations/list" || !ending || asked[route]! < ending.at) return answer;
  return answer.then((list) => list.replaceAll('"status":"running"', `"status":"${ending.status}"`));
}, runs));
useNative({
  ...(tellsTextSize === undefined ? {} : { tellsTextSize: () => tellsTextSize }),
  mcpServerPath: async () => mcpServer,
  inFlatpak: async () => flatpak,
  saveTextFile: async ({ fileName }) => {
    saved.push(fileName);
    void Storage.setItem("test.saved", JSON.stringify(saved));
    return `/documents/${fileName}`;
  },
  showInFileManager: async (path) => void Storage.setItem("test.shown", path),
  allowNotifications: async () => void Storage.setItem("test.notifications.asked", "true"),
  notify: async (news) => {
    told.push(news);
    void Storage.setItem("test.notifications", JSON.stringify(told));
  },
});

mount(() => (
  <Window id="main" titleBar={titleBarOptions} defaultSize={size}>
    {() => <App />}
  </Window>
));
