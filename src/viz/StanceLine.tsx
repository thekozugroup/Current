import { Canvas, Text, token, View } from "nsh";
import { captionSize, grown } from "../ui";
import type { AgentState } from "../api/types";
import { stretches } from "./chart-geometry";
import { bandOf, pointName, positionNames, positionOf } from "./format";
import { STANCE_LIMIT } from "./limits";
import { drawUnclear, drawView } from "./marks";

const plotHeight = (): number => grown(72);
/** The line under the plot for the points without a clear view. */
const unclearLine = (): number => grown(18);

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
        style={{ height: plotHeight() + (unclear() ? unclearLine() : 0) }}
        draw={(cx, { width }) => {
          const inset = 7;
          const { states } = props;
          const x = (index: number) => inset + (index / Math.max(1, states.length - 1)) * (width - inset * 2);
          // Without a view there is no height to draw it at: it goes under the plot and parts the line.
          const y = (stance: number | null) =>
            stance === null ? plotHeight() + unclearLine() / 2 : inset + ((1 - stance) / 2) * (plotHeight() - inset * 2);
          cx.strokeStyle = token("border");
          cx.lineWidth = 1;
          cx.beginPath();
          for (const limit of [STANCE_LIMIT, -STANCE_LIMIT]) {
            cx.moveTo(0, y(limit));
            cx.lineTo(width, y(limit));
          }
          cx.stroke();
          cx.strokeStyle = token("mark");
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
              drawUnclear(cx, x(index), y(null), captionSize());
            } else {
              drawView(cx, bandOf(stance), { x: x(index), y: y(stance) }, index === props.current ? 4.5 : 3.5, token("background"));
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
        <View class="justify-between py-0.5" style={{ height: plotHeight() }}>
          <Text class="text-xs text-subtle-foreground">Support</Text>
          <Text class="text-xs text-subtle-foreground">Neutral</Text>
          <Text class="text-xs text-subtle-foreground">Oppose</Text>
        </View>
        <If when={unclear()}>
          <View class="justify-center" style={{ height: unclearLine() }}>
            <Text class="text-xs text-subtle-foreground">No clear view</Text>
          </View>
        </If>
      </View>
    </View>
  );
}
