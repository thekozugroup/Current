import { signal } from "nsh";
import { describe, expect, open, test, type App } from "nsh/test";
import theme from "../theme.json";
import { accentShades } from "../src/ui/accent";
import { contrast, mix } from "../src/ui/colors";
import { spokenState } from "../src/ui/field";
import { createResting } from "../src/ui/resting";
import { shootStill } from "./shoot";

const looks = ["light", "dark"] as const;
type Name = keyof (typeof theme.cssVars)["light"];
const surfaces: Name[] = ["background", "card", "popover", "sidebar", "selection"];

/** A surface with a see-through color, `#rrggbbaa`, over it. */
const washed = (surface: string, wash: string): string => mix(surface, wash.slice(0, 7), Number.parseInt(wash.slice(7), 16) / 255);

test("a width under a drag counts at its first step and where it comes to rest, and at no step between", async () => {
  // Timers that are due when the test says so, however long the machine takes.
  const [setTimer, clearTimer] = [globalThis.setTimeout, globalThis.clearTimeout];
  const due = new Map<number, () => void>();
  let made = 0;
  const step = (): Promise<void> => new Promise((resolve) => setTimer(resolve, 0));
  globalThis.setTimeout = ((act: () => void) => {
    made += 1;
    due.set(made, act);
    return made;
  }) as typeof setTimeout;
  globalThis.clearTimeout = ((id?: number) => void due.delete(id ?? 0)) as typeof clearTimeout;
  try {
    const width = signal({ at: 0 });
    const resting = createResting(width, { firstAtOnce: true });
    const counted = new Set<number>();
    for (let at = 1; at <= 10; at += 1) {
      width.set({ at });
      await step();
      counted.add(resting().at);
    }
    expect([...counted]).toEqual([1]);
    expect(due.size).toBe(1);
    for (const [id, act] of [...due]) {
      due.delete(id);
      act();
    }
    expect(resting().at).toBe(10);
    width.set({ at: 11 });
    await step();
    expect(resting().at).toBe(11);
  } finally {
    [globalThis.setTimeout, globalThis.clearTimeout] = [setTimer, clearTimer];
  }
});

for (const late of [0, 30, 400]) {
  test(`a field that takes the focus ${late} ms after its page is shown keeps it`, async () => {
    const app = await open("./Arrival.tsx", { platform: "linux", storage: { late: JSON.stringify(late) } });
    await app.press("role:button[Go on]");
    await app.waitFor("label:Field");
    await app.wait(late + 300);
    await app.keyboard.press("w");
    await app.waitUntil(() => app.value("label:Field") === "w");
  });
}

describe("the accent", () => {
  // The accents macOS offers, Windows' and GNOME's own, and the two ends.
  const accents = ["#007aff", "#a550a7", "#f74f9e", "#ff5257", "#f7821b", "#ffc600", "#62ba46", "#8c8c8c", "#0078d4", "#3584e4", "#000000", "#ffffff"];
  for (const look of looks) {
    const tokens = theme.cssVars[look];
    test(`is readable in ${look}, whatever color the person chose`, () => {
      for (const accent of [theme.cssVars.light.primary, ...accents]) {
        const { primary, control, "control-lit": lit, "primary-active": pressed } = accentShades(accent, look);
        expect(contrast(primary!, "#ffffff") >= 4.5).toBe(true);
        expect(contrast(pressed!, "#ffffff") >= 4.5).toBe(true);
        expect(contrast(primary!, tokens.card) >= 3).toBe(true);
        // The row that Return takes in a menu and in search is told from the others by this fill.
        expect(contrast(primary!, tokens.popover) >= 3).toBe(true);
        for (const surface of ["background", "card", "popover"] as const) {
          expect(contrast(control!, tokens[surface]) >= 4.5).toBe(true);
          for (const wash of ["accent", "accent-active"] as const) expect(contrast(lit!, washed(tokens[surface], tokens[wash])) >= 4.5).toBe(true);
        }
        for (const surface of surfaces) expect(contrast(control!, tokens[surface]) >= 3).toBe(true);
      }
    });
    test(`of the app's own is what the theme holds in ${look}`, () => {
      for (const [name, color] of Object.entries(accentShades(theme.cssVars.light.primary, look))) {
        expect(`${name} ${tokens[name as Name]}`).toBe(`${name} ${color}`);
      }
    });
    test(`leaves marks that stand for something at 3:1 in ${look}`, () => {
      for (const surface of surfaces) expect(contrast(tokens.mark, tokens[surface]) >= 3).toBe(true);
    });
  }
});

const controls = (fontScale: number, colorScheme: "light" | "dark" = "light", platform: "linux" | "macos" = "linux"): Promise<App> =>
  open("./Controls.tsx", { platform, width: 1500, height: 900, fontScale, colorScheme });

describe("the controls", () => {
  test("grow with the system's text size", async () => {
    const heights = (app: App) =>
      ["role:button[Test connection]", "label:Name", "label:Model", "role:tab[Overview]", "role:button[Search]"].map(
        (one) => app.layout(one)?.height,
      );
    const [usual, larger] = [heights(await controls(1)), heights(await controls(1.3))];
    expect(usual).toEqual([28, 28, 28, 24, 28]);
    expect(larger).toEqual([37, 37, 37, 32, 37]);
  });

  test("grow their icons with the text beside them", async () => {
    const button = (app: App) => app.layout("role:button[Remove Support]")!;
    const [usual, larger] = [button(await controls(1)), button(await controls(1.3))];
    expect([usual.width, usual.height, larger.width, larger.height]).toEqual([24, 24, 32, 32]);
    const icon = (app: App) => app.layout("id:corner-icon")!.width;
    expect([icon(await controls(1)), icon(await controls(1.3))]).toEqual([12, 16]);
  });

  test("tell screen readers what is wrong with a field", async () => {
    const app = await controls(1);
    expect(app.accessibility("label:Base URL")?.description).toBe("Enter a full URL, for example https://api.example.com/v1.");
    expect(app.accessibility("label:Lowest")?.description).toBe("The lowest value is above the highest");
    expect([spokenState("Too long"), spokenState(undefined)]).toEqual([{ invalid: true }, { invalid: false }]);
  });

  test("let a card move the focus to the button on its corner", async () => {
    const app = await controls(1);
    await app.press("role:button[Go to the corner]");
    await app.keyboard.press("enter");
    await app.waitFor("text:Removed");
  });

  test("tell their shortcut where no menu bar does", async () => {
    const app = await controls(1);
    for (const [control, keys] of [["role:tab[Simulation]", "Ctrl+2"], ["role:button[Test connection]", "Ctrl+T"]] as const) {
      await app.hover(control);
      await app.waitFor(`text:${keys}`);
    }
  });

  for (const platform of ["linux", "macos"] as const) {
    test(`show the text they cut to the keyboard as well on ${platform}`, async () => {
      const app = await controls(1.3, "light", platform);
      const whole = () => app.count("text:Raise the monthly plan to $49 for everyone");
      const before = whole();
      for (let steps = 0; whole() === before && steps < 40; steps += 1) await app.keyboard.press("tab");
      expect(whole()).toBe(before + 1);
      await app.keyboard.press("shift+tab");
      await app.waitUntil(() => whole() === before);
    });
  }

  test("say how far a run is", async () => {
    const app = await controls(1);
    expect(app.accessibility("label:Round 13 of 20")?.value).toBe("13 of 20");
  });

  for (const look of looks) {
    test(`have pictures at a larger text size in ${look}`, async () => {
      const app = await controls(1.3, look);
      for (const column of [0, 1, 2]) {
        const { x, width } = app.layout(`id:column-${column}`)!;
        for (const kind of ["role:button", "role:tab", "text:/./"]) {
          const inside = `id:column-${column} >> ${kind}`;
          for (let nth = 0; nth < app.count(inside); nth += 1) {
            const control = app.layout(`${inside} >> nth=${nth}`)!;
            expect([control.x >= x, control.x + control.width <= x + width + 0.5]).toEqual([true, true]);
          }
        }
        expect(x + width <= 1500).toBe(true);
      }
      await shootStill(app, `shell-controls-larger-${look}`);
    }, 120_000);
  }
});
