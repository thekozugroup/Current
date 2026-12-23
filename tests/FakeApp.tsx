/**
 * The app on `fake-core.ts`, for the tests of the interface. What the core holds at the start comes from the
 * test, as JSON in the app's storage: see `openFake`.
 */
import { mount, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { useTransport } from "../src/api/client";
import { useNative } from "../src/api/native";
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
}

const text = await Storage.getItem("test.setting");
const { size, mcpServer = null, flatpak = false, ...scenario } = JSON.parse(text ?? "{}") as Setting;
const saved: string[] = [];
const core = fakeCore(scenario);
/** How often the app asked for each route. */
const asked: Record<string, number> = {};
useTransport((route, body) => {
  asked[route] = (asked[route] ?? 0) + 1;
  void Storage.setItem("test.asked", JSON.stringify(asked));
  return core(route, body);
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
});

mount(() => (
  <Window id="main" titleBar={titleBarOptions} defaultSize={size}>
    {() => <App />}
  </Window>
));
