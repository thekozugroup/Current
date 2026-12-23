/**
 * The app on `fake-core.ts`, for the tests of the interface. What the core holds at the start comes from the
 * test, as JSON in the app's storage: see `openFake`.
 */
import { mount, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { useTransport } from "../src/api/client";
import { type News, useNative } from "../src/api/native";
import { App } from "../src/shell/App";
import { titleBarOptions } from "../src/shell/window";
import { fakeCore, type Scenario } from "./fake-core";

/** What a test asks for. The size counts with `--target`, where the window does not follow the test's own. */
export interface Setting extends Scenario {
  size?: { width: number; height: number };
  /** Where the MCP server is, `null` for a copy of the app without one. */
  mcpServer?: string | null;
  /** The app runs as its Flatpak. */
  flatpak?: boolean;
  /** What each of these routes fails with, one message for each time, before it answers. */
  failing?: Record<string, string[]>;
  /** How every run that is going ends, from this reading of the simulations on. */
  ending?: { at: number; status: "completed" | "failed" };
}

const text = await Storage.getItem("test.setting");
const { size, failing = {}, ending, mcpServer = null, flatpak = false, ...scenario } = JSON.parse(text ?? "{}") as Setting;
const saved: string[] = [];
const told: News[] = [];
const core = fakeCore(scenario);
/** How often the app asked for each route. */
const asked: Record<string, number> = {};
useTransport((route, body) => {
  asked[route] = (asked[route] ?? 0) + 1;
  void Storage.setItem("test.asked", JSON.stringify(asked));
  const message = failing[route]?.shift();
  if (message) return Promise.reject(new Error(JSON.stringify({ code: "internal", message, fields: [], remoteText: null })));
  const answer = core(route, body);
  if (route !== "simulations/list" || !ending || asked[route]! < ending.at) return answer;
  return answer.then((list) => list.replaceAll('"status":"running"', `"status":"${ending.status}"`));
});
useNative({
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
