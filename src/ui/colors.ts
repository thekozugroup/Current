/** Arithmetic on colors written as `#rrggbb`: how light one is, and how far that is from another. */

const channels = (color: string): number[] => [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16) / 255);

/** A color between two others, `part` of the way to `to`. */
export function mix(color: string, to: string, part: number): string {
  const end = channels(to);
  const between = channels(color).map((value, nth) => Math.round(255 * (value + (end[nth]! - value) * part)));
  return `#${between.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

/** How light a color is to the eye, from 0 to 1, as WCAG 2.1 measures it. */
export function luminance(color: string): number {
  const [red, green, blue] = channels(color).map((value) =>
    value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * red! + 0.7152 * green! + 0.0722 * blue!;
}

/** The contrast of two colors, from 1 to 21. */
export function contrast(one: string, other: string): number {
  const [dark, light] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (light! + 0.05) / (dark! + 0.05);
}

/** The color itself where it is light and dark enough, else the nearest shade of it that is. */
export function shade(color: string, { from = 0, to = 1 }: { from?: number; to?: number }): string {
  const target = luminance(color) > to ? "#000000" : "#ffffff";
  for (let part = 0; part < 1; part += 0.01) {
    const next = mix(color, target, part);
    if (luminance(next) >= from && luminance(next) <= to) return next;
  }
  return target;
}
