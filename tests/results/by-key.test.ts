/** What the shell does for people on the keyboard and those who hear the screen: where the focus goes, what scrolls, what is said. */
import { describe, expect, test, type App } from "nsh/test";
import { headless, onPlatform, popupsGone } from "../open-fake";
import { shootStill } from "../shoot";
import { BETWEEN_KEYS, openResults, openRun, storedLayout, TOOLTIP_WAIT } from "./open-results";

const RUN = "Close the street all week";
const low = { width: 1180, height: 560 };
const tall = { width: 1180, height: 1400 };
const ACCENT = "#006fe8ff";

async function openDashboard(size = low, platform: "linux" | "macos" = "linux"): Promise<App> {
  const app = await openResults({ runs: [{ name: RUN }], size }, { platform, storage: storedLayout([{ kind: "report", size: "large", outcome: null }, { kind: "support", size: "small", outcome: null }, { kind: "tone", size: "medium", outcome: null }]) });
  await openRun(app, RUN);
  await app.waitFor("id:widget-support");
  return app;
}

describe("a long sheet", () => {
  test("scrolls by key while its button has the focus", async () => {
    const app = await openDashboard();
    await app.press("id:open-report");
    const summary = "id:widget-detail >> role:header >> nth=1";
    await app.waitFor(summary);
    // The systems scroll what is under the pointer. Here it is beside the sheet.
    await app.hover("id:sidebar-new-simulation");
    const top = () => app.layout(summary)!.y;
    const start = top();
    await app.keyboard.press("pagedown");
    await app.waitUntil(() => top() < start - 100);
    await app.keyboard.press("home");
    await app.waitUntil(() => top() === start);
    await app.keyboard.press("down");
    await app.waitUntil(() => top() < start);
    await app.keyboard.press("up");
    await app.waitUntil(() => top() === start);
    await app.keyboard.press("end");
    await app.waitUntil(() => top() < start - 100);
    await app.keyboard.press("enter");
    await app.waitFor("id:widget-detail", { state: "gone" });
  }, 120_000);
});

async function removeTone(app: App): Promise<void> {
  await app.press("id:more-tone");
  await app.press("role:menuitem[Remove Widget]");
  await popupsGone(app);
  await app.waitFor("text:Removed: Tone");
}

/** Goes by Tab to the button that closes the notice at the foot. Its name shows as the focus reaches it. */
async function goToDismiss(app: App): Promise<void> {
  for (let steps = 0; app.texts().at(-1) !== "Dismiss" && steps < 40; steps += 1) {
    await app.keyboard.press("tab");
    await app.wait(BETWEEN_KEYS);
  }
  expect(app.texts().at(-1)).toBe("Dismiss");
}

/** What Return opens tells where the focus is. */
async function returnOpens(app: App, widget: string): Promise<void> {
  await app.keyboard.press("enter");
  await app.waitFor(`id:widget-detail >> role:header[${widget}]`);
}

describe("a change of the widgets outside edit mode", () => {
  test("is taken back by key, and the focus goes to its widget", async () => {
    const app = await openDashboard(tall);
    await removeTone(app);
    await app.keyboard.press("mod+z");
    await app.waitFor("id:widget-tone");
    await app.waitFor("text:Removed: Tone", { state: "gone" });
    await returnOpens(app, "Tone");
    await app.keyboard.press("escape");
    await app.waitFor("id:widget-detail", { state: "gone" });
    await app.keyboard.press("shift+mod+z");
    await app.waitFor("id:widget-tone", { state: "gone" });
  }, 120_000);

  test("leaves the focus on its widget when Undo in the notice takes it back", async () => {
    if (onPlatform()) return;
    const app = await openDashboard(tall);
    await removeTone(app);
    await goToDismiss(app);
    await app.keyboard.press("shift+tab");
    await app.wait(BETWEEN_KEYS);
    await app.keyboard.press("enter");
    await app.waitFor("id:widget-tone");
    await app.wait(BETWEEN_KEYS);
    await returnOpens(app, "Tone");
  }, 120_000);

  test("leaves the focus on a widget when the notice is closed", async () => {
    if (onPlatform()) return;
    const app = await openDashboard(tall);
    await removeTone(app);
    await goToDismiss(app);
    await app.keyboard.press("enter");
    await app.waitFor("text:Removed: Tone", { state: "gone" });
    await app.wait(BETWEEN_KEYS);
    await returnOpens(app, "Report");
  }, 120_000);
});

test("a notice that is not about a widget leaves the focus on the page's menu", async () => {
  if (onPlatform()) return;
  const app = await openDashboard(tall);
  await app.keyboard.press("mod+e");
  await app.waitFor("text:/^Saved as /");
  await goToDismiss(app);
  await app.keyboard.press("enter");
  await app.waitFor("text:/^Saved as /", { state: "gone" });
  await app.wait(BETWEEN_KEYS);
  await app.keyboard.press("enter");
  await app.waitFor("role:menuitem[Edit Widgets]");
}, 120_000);

for (const platform of ["linux", "macos"] as const) {
  test(`an open menu has no tooltip of its button over it on ${platform}`, async () => {
    const app = await openDashboard(tall, platform);
    const tooltip = `More for ${RUN}`;
    const before = app.count(`text:${tooltip}`);
    await app.press("id:page-menu");
    await app.waitFor("role:menuitem[Edit Widgets]");
    // The pointer goes to an entry and back to the button, and rests there.
    await app.hover("role:menuitem[Edit Widgets]");
    await app.hover("id:page-menu");
    await app.wait(TOOLTIP_WAIT);
    expect(app.count(`text:${tooltip}`)).toBe(before);
    // Without its menu the button still says what it is.
    await app.keyboard.press("escape");
    await popupsGone(app);
    await app.hover("id:sidebar-new-simulation");
    await app.hover("id:page-menu");
    await app.waitUntil(() => app.count(`text:${tooltip}`) === before + 1);
  }, 120_000);
}

test("the row that Return takes is filled with the accent, its words are white, and it is the only one", async () => {
  const app = await openDashboard(tall);
  await app.press("id:page-menu");
  await app.waitFor("role:menuitem[Edit Widgets]");
  for (const label of ["Edit Widgets", "Show Setup", "Delete…"]) {
    for (let steps = 0; app.viewStyle(`role:menuitem[${label}]`)?.backgroundColor !== ACCENT && steps < 12; steps += 1) {
      await app.keyboard.press("down");
      await app.wait(BETWEEN_KEYS);
    }
    expect(app.viewStyle(`role:menuitem[${label}]`)?.backgroundColor).toBe(ACCENT);
    expect(app.spanStyle(`role:menuitem[${label}] >> text:${label}`)?.color).toBe("#ffffffff");
    const filled = Array.from({ length: app.count("role:menuitem") }, (_, nth) => app.viewStyle(`role:menuitem >> nth=${nth}`)?.backgroundColor).filter(Boolean);
    expect(filled).toEqual([ACCENT]);
  }
}, 120_000);

for (const colorScheme of ["light", "dark"] as const) {
  test(`the page's menu beside cut names has a picture in ${colorScheme}`, async () => {
    const app = await openResults({ runs: [{ name: RUN }, { name: "Close the street at weekends" }] }, { colorScheme });
    // Headless, every text has the width of its box, so nothing is cut.
    if (!headless(app)) await app.waitFor("role:tree >> text:/^Close the st.*… at weekends$/");
    await openRun(app, RUN);
    await app.press("id:page-menu");
    await app.keyboard.press("down");
    await shootStill(app, `shell-menu-${colorScheme}`);
  }, 60_000);
}
