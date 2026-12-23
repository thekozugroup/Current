/** The app on `fake-results.ts`. The test says which simulations there are: see `openResults`. */
import { mount, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { useTransport } from "../../src/api/client";
import { useNative } from "../../src/api/native";
import { App } from "../../src/shell/App";
import { titleBarOptions } from "../../src/shell/window";
import { fakeResults, type FakeRun } from "./fake-results";

export interface ResultsSetting {
  runs?: FakeRun[];
  size?: { width: number; height: number };
}

const { size, runs } = JSON.parse((await Storage.getItem("test.setting")) ?? "{}") as ResultsSetting;
const requests: Record<string, number> = {};
useTransport(
  fakeResults({
    runs,
    onRequest: (route) => {
      requests[route] = (requests[route] ?? 0) + 1;
      void Storage.setItem("test.requests", JSON.stringify(requests));
    },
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
