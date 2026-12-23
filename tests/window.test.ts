import { describe, expect, test } from "nsh/test";
import { TITLE_BAR_HEIGHT, trafficLightOffset } from "../src/shell/window";

describe("the traffic lights", () => {
  for (const [macos, frame] of [
    [14, 16],
    [26, 14],
  ] as const) {
    test(`are centred in the title bar on macOS ${macos}`, () => {
      expect(trafficLightOffset(macos).y + frame / 2).toBe(TITLE_BAR_HEIGHT / 2);
    });
  }
});
