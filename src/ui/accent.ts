import { accentColor, effect, setTheme, untracked } from "nsh";
import theme from "../../theme.json";
import { mix, shade } from "./colors";

/**
 * The accent of every control: the one the person chose in the system's settings, or `null` for the app's own, the
 * blue in `theme.json`. This is the one place that decides it. For an accent that is always the app's own, return
 * `null` here; for another one, return its color.
 */
const accent = (): string | null => accentColor();

/**
 * The shades an accent is used in. `primary` is a fill with white words on it, and `control` a word, a mark or the
 * focus ring on the app's surfaces. `control-lit` is a word on one that lights up under the pointer. The limits are luminances: they give words 4.5:1 and the rest 3:1 on the
 * surfaces of `theme.json`, whatever color the person chose. `theme.json` holds what this makes of the app's own.
 */
export function accentShades(color: string, look: "light" | "dark"): Record<string, string> {
  const fill = shade(color, look === "light" ? { to: 0.18 } : { from: 0.16, to: 0.18 });
  return {
    primary: fill,
    "primary-hover": mix(fill, "#000000", 0.1),
    "primary-active": mix(fill, "#000000", 0.2),
    control: shade(color, look === "light" ? { to: 0.135 } : { from: 0.32 }),
    "control-lit": shade(color, look === "light" ? { to: 0.135 } : { from: 0.4 }),
  };
}

function show(color: string | null): void {
  const { light, dark } = theme.cssVars;
  if (color === null) return setTheme(null);
  setTheme({
    cssVars: {
      ...theme.cssVars,
      light: { ...light, ...accentShades(color, "light") },
      dark: { ...dark, ...accentShades(color, "dark") },
    },
  });
}

/** Gives the controls the system's accent, and the new one whenever the person changes it in the system's settings. */
export function followAccent(): void {
  let shown = untracked(accent);
  if (shown !== null) show(shown);
  effect(() => {
    const color = accent();
    // Not in the effect itself: a new theme is a change of its own.
    queueMicrotask(() => {
      if (color !== shown) show((shown = color));
    });
  });
}
