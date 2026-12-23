/** Every widget at every size, and what it takes to arrange them, with a picture of each: `nsh test --target linux`. */
import { test } from "nsh/test";
import { sizesOf, type Widget, widgetKinds, type WidgetSize, writeLayout } from "../../src/pages/simulation/dashboard/layout";
import { shoot } from "../shoot";
import { openResults, openRun } from "./open-results";
import { choose } from "../open-fake";

const every = (size: WidgetSize): Widget[] =>
  widgetKinds
    .flatMap((kind) => (kind === "decisions" ? [0, 1, 2, null] : [null]).map((outcome) => ({ kind, outcome, size })))
    .filter((widget) => sizesOf(widget).includes(size));
const heights: Record<WidgetSize, number> = { small: 780, medium: 1660, large: 1700 };

for (const colorScheme of ["light", "dark"] as const) {
  for (const size of ["small", "medium", "large"] as const) {
    test(`every ${size} widget, ${colorScheme}`, async () => {
      const app = await openResults(
        { runs: [{ name: "Full", people: size === "small" ? 28 : 120, segments: 5 }], size: { width: 1180, height: heights[size] } },
        { colorScheme, storage: { "dashboard.layout": writeLayout(every(size)) } },
      );
      await openRun(app, "Full");
      await app.waitFor(size === "small" ? "id:widget-tone" : "id:widget-opinion");
      await app.wait(500);
      await shoot(app, `results-dash-every-${size}-${colorScheme}`);
    }, 60_000);
  }

  test(`a widget's menu, edit mode and an arrangement of one's own, ${colorScheme}`, async () => {
    const app = await openResults({ runs: [{ name: "Full" }] }, { colorScheme });
    await openRun(app, "Full");
    await app.waitFor("id:widget-support");
    await app.press("id:more-support");
    await app.waitFor("text:Move Later");
    await app.wait(250);
    await shoot(app, `results-dash-menu-${colorScheme}`);
    await choose(app, "text:Medium");
    await app.press("id:more-support");
    await choose(app, "text:Edit Widgets");
    await app.press("id:remove-opinion");
    await app.press("id:remove-sentiment");
    await app.waitFor("id:add-opinion");
    await app.wait(250);
    await shoot(app, `results-dash-edit-${colorScheme}-1`);
    await app.scroll("id:overview", 4000);
    await app.wait(300);
    await shoot(app, `results-dash-edit-${colorScheme}-2`);
    await app.press("id:add-decisions-1");
    await app.scroll("id:overview", -8000);
    await app.press("role:button[Reset to default]");
    await app.wait(300);
    await shoot(app, `results-dash-reset-${colorScheme}`);
    await app.press("role:button[Cancel]");
    await app.press("role:button[Done]");
    await app.waitFor("id:widget-gallery", { state: "gone" });
    await app.wait(300);
    await shoot(app, `results-dash-custom-${colorScheme}`);
  }, 60_000);
}
