/** A long name can be read without the pointer: by key where it is cut, in the people and the posts, and whole in the table of a space. */
import { expect, open, test, type App } from "nsh/test";
import { pressAndSee } from "../shoot";
import { SPACE } from "./fake-results";
import { LONG_NAME, LONG_OCCUPATION, LONG_RUN } from "./long-names";
import { openRun } from "./open-results";

const row = `role:button[Open ${LONG_RUN}]`;

type System = "linux" | "macos";

async function openSpace(platform: System = "linux"): Promise<App> {
  const app = await open("./LongNamesApp.tsx", { platform, width: 1180, height: 780 });
  await app.press(`role:treeitem[${SPACE}]`);
  await app.waitFor(row);
  return app;
}

async function openList(list: "People" | "Posts", platform: System): Promise<App> {
  const app = await openSpace(platform);
  await openRun(app, LONG_RUN, "Simulation");
  await app.waitFor("id:agent-graph");
  await app.press(`text:${list}`);
  return app;
}

/** What the tooltip says, which is over all else and so the last text. A row tells each of its cut texts on a line. */
const told = (app: App): string[] => app.texts().at(-1)!.split("\n");

/** Presses Tab, `most` times at most, until the tooltip has `text`. */
async function tabTo(app: App, text: string, most: number): Promise<void> {
  for (let step = 0; step < most && !told(app).includes(text); step += 1) {
    await pressAndSee(app, "tab");
  }
  expect(told(app)).toContain(text);
}

// macOS opens no tooltip for the focus by itself, the other systems do.
for (const platform of ["linux", "macos"] as const) {
  test(`the row of someone in the list of people tells the name and the occupation on ${platform}`, async () => {
    const app = await openList("People", platform);
    await app.type("id:find-person", "Bartholomew");
    await app.waitUntil(() => app.count(`text:${LONG_NAME}`) === 1);
    await tabTo(app, LONG_NAME, 3);
    expect(told(app)).toEqual([LONG_NAME, LONG_OCCUPATION]);
  }, 60_000);

  test(`a post tells the occupation of its author, and the name on ${platform}`, async () => {
    const app = await openList("Posts", platform);
    await app.waitFor(`text:${LONG_NAME}`);
    // The first post is by someone with a short name, the second by the one with the long name.
    await tabTo(app, LONG_OCCUPATION, 60);
    await tabTo(app, LONG_NAME, 10);
  }, 60_000);
}

test("the table of a space has the whole name, on more lines", async () => {
  const app = await openSpace();
  const name = app.layout(`${row} >> text:${LONG_RUN}`)!;
  const line = app.layout(`${row} >> text:28`)!;
  expect(name.height >= 2 * line.height).toBe(true);
  expect(name.clipped).toBe(false);
}, 60_000);

test("the title of a page tells the whole name by key", async () => {
  const app = await openSpace();
  await openRun(app, LONG_RUN);
  for (let step = 0; step < 12 && !told(app).includes(LONG_RUN); step += 1) await pressAndSee(app, "shift+tab");
  expect(told(app)).toEqual([LONG_RUN]);
}, 60_000);
