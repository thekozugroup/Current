/**
 * The main states in both appearances. `nsh test tests/screens.test.tsx --target linux --headless` keeps
 * their pictures as `.nsh/shot-*.png`.
 */
import { open, test } from "nsh/test";
import { shoot } from "./shoot";
import { choose } from "./open-fake";

const simulation = "role:treeitem[Close Harbour Street to cars]";

for (const colorScheme of ["light", "dark"] as const) {
  test(`the shell in ${colorScheme}`, async () => {
    const app = await open("./FakeApp.tsx", { platform: "linux", width: 1180, height: 780, colorScheme });
    const shot = (name: string) => shoot(app, `${colorScheme}-${name}`);
    await app.waitFor("role:button[Load sample space]");
    await shot("01-first-run");
    await app.press("role:button[Load sample space]");
    await app.waitFor("role:treeitem[Pricing changes]");
    await app.press("label:Expand City transit");
    await shot("02-simulation-overview");
    await app.press(simulation);
    await app.press("role:tab[Simulation]");
    await app.hover("role:treeitem[City transit]");
    await shot("03-simulation-tab-row-hover");
    await app.press("id:page-menu");
    await shot("04-page-menu");
    await app.keyboard.press("escape");
    await app.press("role:treeitem[Pricing changes]");
    await shot("05-space");
    await app.keyboard.press("mod+n");
    await shot("06-new-simulation");
    await app.press("role:button[Search]");
    await app.type("id:search-field", "h");
    await shot("07-search");
    await app.keyboard.press("escape");
    await app.press("role:button[Settings]");
    await shot("08-settings");
    await app.press("label:New space");
    await shot("09-dialog");
    await app.press("role:button[Cancel]");
    await app.press(simulation);
    await app.keyboard.press("down");
    await shot("10-tree-keyboard-focus");
    await app.press("label:Hide sidebar");
    await shot("11-sidebar-hidden");
    await app.press("id:page-menu");
    await choose(app, "role:menuitem[Delete…]");
    await shot("12-delete");
  }, 120_000);

  test(`the controls in ${colorScheme}`, async () => {
    const app = await open("./Controls.tsx", { platform: "linux", width: 1180, height: 780, colorScheme });
    await app.hover("role:button[Hovered]");
    await shoot(app, `${colorScheme}-20-controls`);
    await app.press("label:Model");
    await shoot(app, `${colorScheme}-21-select-open`);
  }, 120_000);
}
