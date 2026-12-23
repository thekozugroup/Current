import { expect, test } from "nsh/test";
import { choose } from "../open-fake";
import { shootStill } from "../shoot";
import { openResults, openRun } from "./open-results";
import { SPACE, usualRuns } from "./fake-results";

for (const colorScheme of ["light", "dark"] as const) {
  test(`an export says where it is until the page changes, in ${colorScheme}`, async () => {
    const app = await openResults({}, { colorScheme });
    await openRun(app, usualRuns[0]!.name);
    const save = async (): Promise<void> => {
      await app.press("id:export-menu");
      await choose(app, "role:menuitem[Report as Markdown…]");
      await app.waitFor("text:/^Saved as .*[.]md$/");
    };
    await save();
    await shootStill(app, `shell-saved-${colorScheme}`);
    await app.press("role:button[Show in Files]");
    expect(app.count("text:/^Saved as/")).toBe(0);
    await save();
    // Another view of the same page keeps it. Another page does not.
    await app.press("role:tab[Simulation]");
    expect(app.count("text:/^Saved as/")).toBe(1);
    await app.press(`role:treeitem[${SPACE}]`);
    expect(app.count("text:/^Saved as/")).toBe(0);
  }, 60_000);
}
