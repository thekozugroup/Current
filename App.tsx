import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { App } from "./src/shell/App";
import { titleBarOptions } from "./src/shell/window";
import { followAccent } from "./src/ui";

followAccent();
mount(() => (
  <Window id="main" titleBar={titleBarOptions}>
    {() => <App />}
  </Window>
));
