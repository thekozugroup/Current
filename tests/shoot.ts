import type { App } from "nsh/test";

/** Keeps a picture of the window, `.nsh/shot-<name>.png`. A run without `--target` draws nothing, so it keeps none. */
export async function shoot(app: App, name: string): Promise<void> {
  try {
    await app.screenshot(`.nsh/shot-${name}.png`);
  } catch (error) {
    if (!(error instanceof Error) || !error.message.startsWith("a screenshot needs a real platform")) throw error;
  }
}
