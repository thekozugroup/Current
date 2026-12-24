/** The app with a person whose name and occupation fit nowhere. For `cut-names.test.ts`. */
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { useTransport } from "../../src/api/client";
import { App } from "../../src/shell/App";
import { titleBarOptions } from "../../src/shell/window";
import { withLibrary } from "../fake-library";
import { LONG_NAME, LONG_OCCUPATION, LONG_RUN } from "./long-names";
import { fakeResults } from "./fake-results";

const core = fakeResults({ runs: [{ name: LONG_RUN }], endpoints: 1 });
useTransport(
  withLibrary(async (route, body) =>
    (await core(route, body))
      .replaceAll('"Bram Berg"', JSON.stringify(LONG_NAME))
      .replaceAll(/"occupation":"[^"]*"/g, `"occupation":${JSON.stringify(LONG_OCCUPATION)}`),
  ),
);

mount(() => (
  <Window id="main" titleBar={titleBarOptions} defaultSize={{ width: 1180, height: 780 }}>
    {() => <App />}
  </Window>
));
