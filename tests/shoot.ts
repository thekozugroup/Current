import type { App } from "nsh/test";
import { headless } from "./kind";

/** Every text, and where a few of them are, spread over the window. Asking for all would take seconds on a platform. */
const look = (app: App): string => {
  const texts = app.texts();
  const step = Math.max(1, Math.ceil(texts.length / 5));
  // The last one is of a popup, where one is open.
  const places = texts.flatMap((_, nth) =>
    nth % step === 0 || nth === texts.length - 1 ? [app.layout(`text:/./ >> nth=${nth}`)] : [],
  );
  return JSON.stringify([texts, places]);
};

/**
 * Waits until the window stands still: its texts are what and where they were for the last six looks. A press during a scroll or
 * a fade would land where its button was a moment ago. This is the one place of the setup's tests that waits for time.
 */
export async function still(app: App): Promise<void> {
  let before = look(app);
  for (let same = 0; same < 6; ) {
    await app.wait(50);
    const now = look(app);
    same = now === before ? same + 1 : 0;
    before = now;
  }
}

/**
 * The texts that reach past the left or right edge of a window that is `width` wide. Headless only: a platform takes
 * seconds to say where every text is.
 */
export const outside = (app: App, width: number): string[] =>
  app.texts().filter((_, nth) => {
    const place = app.layout(`text:/./ >> nth=${nth}`);
    return place !== null && (place.x < 0 || place.x + place.width > width + 0.5);
  });

/** Keeps a picture of the window once it stands still. */
export async function shootStill(app: App, name: string): Promise<void> {
  await still(app);
  await shoot(app, name);
}

/** Keeps a picture of the window, `.nsh/shot-<name>.png`. A headless run draws nothing, so it keeps none. */
export async function shoot(app: App, name: string): Promise<void> {
  if (!headless) await app.screenshot(`.nsh/shot-${name}.png`);
}

/** How long a key may take to show. One that changes nothing on screen, as a stop without a ring, takes all of it. */
const KEY_SHOWS = 500;
/**
 * Presses a key and waits until the window looks otherwise. A platform moves the focus on its own time, and a test cannot
 * ask it where the focus is, but its ring shows. The headless app is done with a key when the press returns.
 */
export async function pressAndSee(app: App, key: string): Promise<void> {
  if (headless) return app.keyboard.press(key);
  const look = async () => (await app.screenshot()).join();
  const before = await look();
  await app.keyboard.press(key);
  const end = Date.now() + KEY_SHOWS;
  while (Date.now() < end && (await look()) === before) await app.wait(10);
}
