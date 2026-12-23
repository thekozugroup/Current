/** The sheet behind every widget, with a picture of each: `nsh test --target linux`. */
import { expect, test } from "nsh/test";
import { defaultLayout, widgetId } from "../../src/pages/simulation/dashboard/layout";
import { shootStill, still } from "../shoot";
import type { FakeRun } from "./fake-results";
import { openResults, openRun } from "./open-results";

const full: FakeRun = { name: "Close the street all week" };
const size = { width: 1180, height: 1000 };

for (const colorScheme of ["light", "dark"] as const) {
  test(`every widget has a sheet with the whole of it, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [full], size }, { colorScheme });
    await openRun(app, full.name);
    await app.waitFor("id:widget-grid");
    await still(app);
    for (const id of defaultLayout.map(widgetId)) {
      await app.press(`id:open-${id}`);
      await app.waitFor("id:widget-detail");
      await shootStill(app, `results-detail-${id}-${colorScheme}`);
      await app.press("role:button[Done]");
      await app.waitFor("id:widget-detail", { state: "gone" });
    }
  }, 400_000);
}

test("charts of a sheet take its whole width", async () => {
  const app = await openResults({ runs: [full], size });
  await openRun(app, full.name);
  const lasts = { agreement: "Final poll", activity: "6", sentiment: "Final poll", tone: "/ of 28$/", "decisions-all": "10, completely fair" };
  for (const [widget, text] of Object.entries(lasts)) {
    const last = `id:widget-detail >> text:${text}`;
    await app.press(`id:open-${widget}`);
    await app.waitFor("id:widget-detail");
    await still(app);
    const sheet = app.layout("id:widget-detail")!;
    const end = app.layout(`${last} >> nth=${app.count(last) - 1}`)!;
    // Up to the margin of the sheet.
    expect(Math.round(sheet.x + sheet.width - end.x - end.width) <= 28).toBe(true);
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-detail", { state: "gone" });
  }
}, 120_000);

test("a poll without a clear view has no bar in its sheet, and who changed is a table", async () => {
  const app = await openResults({ runs: [full, { name: "Nobody answered", silent: true }] });
  await openRun(app, full.name);
  await app.press("id:open-changed");
  await app.waitFor("id:widget-detail >> role:table[Views in the first answers, by row, and the latest, by column]");
  await app.press("role:button[Done]");
  await app.waitFor("id:widget-detail", { state: "gone" });
  await app.press("role:treeitem[Nobody answered]");
  await app.press("id:open-support");
  await app.waitFor("id:widget-detail");
  expect(app.count("id:widget-detail >> role:image[/[Ss]upport/]")).toBe(0);
}, 120_000);
