/** The app on `fake-results.ts`. The test says which simulations there are: see `openResults`. */
import { mount, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { useTransport } from "../../src/api/client";
import { useNative } from "../../src/api/native";
import { App } from "../../src/shell/App";
import { titleBarOptions } from "../../src/shell/window";
import { withLibrary } from "../fake-library";
import { fakeResults, type FakeRun } from "./fake-results";

export interface ResultsSetting {
  runs?: FakeRun[];
  endpoints?: number;
  size?: { width: number; height: number };
  /** What each of these routes fails with, one message for each time, before it answers. */
  failing?: Record<string, string[]>;
  /** How many milliseconds each of these routes takes. The others answer at once. */
  slow?: Record<string, number>;
}

const { size, failing = {}, slow = {}, ...scenario } = JSON.parse((await Storage.getItem("test.setting")) ?? "{}") as ResultsSetting;
const requests: Record<string, number> = {};
/** How many points of the graph the app had each time it asked for more. */
const graphs: number[] = [];
const core = fakeResults({
  ...scenario,
  onRequest: (route, body) => {
    requests[route] = (requests[route] ?? 0) + 1;
    void Storage.setItem("test.requests", JSON.stringify(requests));
    if (route !== "simulations/graph") return;
    graphs.push((JSON.parse(body) as { after?: number }).after ?? 0);
    void Storage.setItem("test.graphs", JSON.stringify(graphs));
  },
});
useTransport(
  withLibrary(async (route, body) => {
    if (slow[route]) await new Promise((resolve) => setTimeout(resolve, slow[route]));
    const message = failing[route]?.shift();
    if (message) throw new Error(JSON.stringify({ code: "internal", message, fields: [], remoteText: null }));
    return core(route, body);
  }),
);
useNative({
  mcpServerPath: async () => null,
  saveTextFile: async (file) => {
    void Storage.setItem("test.saved", JSON.stringify(file));
    return `/documents/${file.fileName}`;
  },
  showInFileManager: async () => {},
});

mount(() => (
  <Window id="main" titleBar={titleBarOptions} defaultSize={size}>
    {() => <App />}
  </Window>
));
