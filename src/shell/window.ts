import { platform } from "nsh";

/** The height of both title-bar rows, in points. Also in `nsh.json`, which the window's first frame uses. */
export const TITLE_BAR_HEIGHT = 44;

/** The left edge the sidebar's icons, the traffic lights and the row content share, in points. */
const CONTENT_INSET = 16;

/**
 * Where macOS puts its traffic lights: the top left corner of the close button's frame.
 *
 * Their centre is the row's (22), the line the toggle and plus icons sit on, and their left edge is the
 * sidebar's content inset (16). Setting an offset turns off the runtime's own vertical centring, so the
 * button's frame height counts: from macOS 26 the frame is taken to be its 14 pt disc, before that 14 by
 * 16 around a 12 pt disc, which starts 1 pt further left to show the same edge.
 */
export function trafficLightOffset(macosMajor: number): { x: number; y: number } {
  const frameHeight = macosMajor >= 26 ? 14 : 16;
  const discInset = macosMajor >= 26 ? 0 : 1;
  return { x: CONTENT_INSET - discInset, y: (TITLE_BAR_HEIGHT - frameHeight) / 2 };
}

const major = Number.parseInt(String(platform.version), 10);

/** The app draws its own title bar; the system keeps its window buttons in it. */
export const titleBarOptions = {
  style: "hidden" as const,
  height: TITLE_BAR_HEIGHT,
  controlsOffset: trafficLightOffset(Number.isNaN(major) ? 26 : major),
};
