import { Canvas, Text, token, View } from "nsh";
import type { AgentState } from "../api/types";
import { stretches } from "./chart-geometry";
import { bandOf, pointName, positionNames, positionOf } from "./format";
import { bandColor, drawUnclear } from "./marks";

const HEIGHT = 72;
/** The line under the plot for the points without a clear view. */
const UNCLEAR = 18;

/** One person's view at each point of the run, over the three bands. `current` marks the frame on screen. */
export function StanceLine(props: { states: AgentState[]; current: number }) {
  const summary = () =>
    props.states.map((state) => `${pointName(state)}: ${positionNames[positionOf(state.stance)].toLowerCase()}`).join(", ");
  const unclear = () => props.states.some((state) => state.stance === null);
  return (
    <View class="flex-row gap-2">
      <Canvas
        role="image"
        accessibilityLabel={`View over time. ${summary()}`}
        class="min-w-0 flex-1"
        style={{ height: HEIGHT + (unclear() ? UNCLEAR : 0) }}
        draw={(cx, { width }) => {
          const inset = 7;
          const { states } = props;
          const x = (index: number) => inset + (index / Math.max(1, states.length - 1)) * (width - inset * 2);
          // Without a view there is no height to draw it at: it goes under the plot and parts the line.
          const y = (stance: number | null) =>
            stance === null ? HEIGHT + UNCLEAR / 2 : inset + ((1 - stance) / 2) * (HEIGHT - inset * 2);
          cx.strokeStyle = token("border");
          cx.lineWidth = 1;
          cx.beginPath();
          for (const limit of [0.2, -0.2]) {
            cx.moveTo(0, y(limit));
            cx.lineTo(width, y(limit));
          }
          cx.stroke();
          cx.strokeStyle = token("subtle-foreground");
          cx.lineWidth = 1.5;
          cx.lineJoin = "round";
          cx.beginPath();
          for (const stretch of stretches(states.map(({ stance }) => stance !== null))) {
            stretch.forEach((at, index) =>
              index === 0 ? cx.moveTo(x(at), y(states[at].stance)) : cx.lineTo(x(at), y(states[at].stance)),
            );
          }
          cx.stroke();
          states.forEach(({ stance }, index) => {
            if (stance === null) {
              drawUnclear(cx, x(index), y(null), 12);
            } else {
              cx.fillStyle = bandColor(bandOf(stance));
              cx.beginPath();
              cx.arc(x(index), y(stance), index === props.current ? 4.5 : 3, 0, Math.PI * 2);
              cx.fill();
            }
            if (index !== props.current) return;
            cx.strokeStyle = token("foreground");
            cx.lineWidth = 1.5;
            cx.beginPath();
            cx.arc(x(index), y(stance), stance === null ? 7.5 : 6, 0, Math.PI * 2);
            cx.stroke();
          });
        }}
      />
      <View accessibilityElementsHidden>
        <View class="justify-between py-0.5" style={{ height: HEIGHT }}>
          <Text class="text-xs text-subtle-foreground">Support</Text>
          <Text class="text-xs text-subtle-foreground">Neutral</Text>
          <Text class="text-xs text-subtle-foreground">Oppose</Text>
        </View>
        <If when={unclear()}>
          <View class="justify-center" style={{ height: UNCLEAR }}>
            <Text class="text-xs text-subtle-foreground">No clear view</Text>
          </View>
        </If>
      </View>
    </View>
  );
}
