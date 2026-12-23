import { describe, expect, test } from "nsh/test";
import config from "../nsh.json";
import { TITLE_BAR_HEIGHT, trafficLightOffset } from "../src/shell/window";

describe("the traffic lights", () => {
  for (const [macos, frame] of [
    [14, 16],
    [26, 14],
  ] as const) {
    test(`are centred in the title bar on macOS ${macos}`, () => {
      expect(trafficLightOffset(macos).y + frame / 2).toBe(TITLE_BAR_HEIGHT / 2);
    });
    test(`start where the sidebar's icons do on macOS ${macos}`, () => {
      // Before macOS 26 the disc stands 1 pt inside its frame.
      expect(trafficLightOffset(macos).x + (frame === 16 ? 1 : 0)).toBe(16);
    });
  }

  test("are placed the same for the window's first frame", () => {
    const { height, controlsOffset } = config.window.titleBar;
    expect({ height, controlsOffset }).toEqual({ height: TITLE_BAR_HEIGHT, controlsOffset: trafficLightOffset(26) });
  });
});
