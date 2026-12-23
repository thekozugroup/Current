import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { App } from "./src/shell/App";
import { titleBarOptions } from "./src/shell/window";

mount(() => (
  <Window id="main" titleBar={titleBarOptions}>
    {() => <App />}
  </Window>
));
