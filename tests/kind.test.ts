/** Holds that both kinds of run are recognised. Else the tests that one of them skips could be skipped in both. */
import { expect, open, test } from "nsh/test";
import { headless } from "./kind";

test("a run knows whether it has a window", async () => {
  const app = await open("./BareApp.tsx", { platform: "linux" });
  // Two things that have nothing to do with how the kind is found: only a platform draws, and only the headless app keeps props.
  const draws = await app.screenshot().then(() => true, () => false);
  let keepsProps = true;
  try {
    app.nativeProps("role:window");
  } catch {
    keepsProps = false;
  }
  expect({ draws, keepsProps }).toEqual({ draws: !headless, keepsProps: headless });
});
