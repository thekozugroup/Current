/**
 * The main states in both appearances. `nsh test tests/screens.test.tsx --target linux --headless` keeps
 * their pictures as `.nsh/shot-*.png`.
 */
import { expect, open, test, type App } from "nsh/test";
import { outside, shootStill } from "./shoot";
import { headless } from "./kind";
import { choose } from "./open-fake";
import { SPACE, usualRuns } from "./results/fake-results";

const [run] = usualRuns;
const simulation = `role:treeitem[${run!.name}]`;

for (const colorScheme of ["light", "dark"] as const) {
  const options = { platform: "linux", width: 1180, height: 780, colorScheme } as const;
  const shot = async (app: App, name: string): Promise<void> => {
    await shootStill(app, `${colorScheme}-${name}`);
    if (headless) expect(outside(app, options.width)).toEqual([]);
  };

  test(`a first run in ${colorScheme}`, async () => {
    const app = await open("./FakeApp.tsx", options);
    await app.waitFor("role:button[Load sample space]");
    await shot(app, "01-first-run");
  }, 120_000);

  test(`the shell in ${colorScheme}`, async () => {
    const app = await open("./results/FakeResultsApp.tsx", options);
    await app.waitFor(`role:treeitem[${SPACE}]`);
    await app.press(`label:Expand ${SPACE}`);
    await app.press(simulation);
    await app.waitFor("id:widget-grid");
    await shot(app, "02-simulation-overview");
    await app.press("role:tab[Simulation]");
    await app.waitFor("id:frame-name");
    await app.hover(`role:treeitem[${SPACE}]`);
    await shot(app, "03-simulation-tab-row-hover");
    await app.press("id:page-menu");
    await shot(app, "04-page-menu");
    await app.keyboard.press("escape");
    await app.press(`role:treeitem[${SPACE}]`);
    // The rows of the tree stand under each other, 28 high and 2 apart, in the sidebar's margins.
    const rows = [SPACE, ...usualRuns.map(({ name }) => name)].map((name) => app.layout(`role:treeitem[${name}]`)!);
    rows.forEach(({ x, y, width, height }, nth) => {
      expect([x, y, width, height]).toEqual([rows[0]!.x, rows[0]!.y + 30 * nth, rows[0]!.width, 28]);
    });
    await shot(app, "05-space");
    await app.keyboard.press("mod+n");
    await shot(app, "06-new-simulation");
    await app.press("role:button[Search]");
    await app.type("id:search-field", "h");
    await shot(app, "07-search");
    await app.keyboard.press("escape");
    await app.press("role:button[Settings]");
    await shot(app, "08-settings");
    await app.press("label:New space");
    await shot(app, "09-dialog");
    await app.press("role:button[Cancel]");
    await app.press(simulation);
    await app.keyboard.press("down");
    await shot(app, "10-tree-keyboard-focus");
    await app.press("label:Hide sidebar");
    await shot(app, "11-sidebar-hidden");
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Delete…]");
    await shot(app, "12-delete");
  }, 120_000);

  test(`the controls in ${colorScheme}`, async () => {
    const app = await open("./Controls.tsx", options);
    await app.hover("role:button[Hovered]");
    await shootStill(app, `${colorScheme}-20-controls`);
    await app.press("label:Model");
    await shootStill(app, `${colorScheme}-21-select-open`);
  }, 120_000);
}
