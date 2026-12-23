import { Canvas, token } from "nsh";
import type { AgentState } from "../api/types";
import { bandNames, bandOf, pointName } from "./format";
import { bandColor } from "./marks";

/** One person's view at each point of the run, over the three bands. `current` marks the frame on screen. */
export function StanceLine(props: { states: AgentState[]; current: number }) {
  const summary = () =>
    props.states.map((state) => `${pointName(state)}: ${bandNames[bandOf(state.stance)].toLowerCase()}`).join(", ");
  return (
    <Canvas
      role="image"
      accessibilityLabel={`View over time. ${summary()}`}
      class="self-stretch"
      style={{ height: 72 }}
      draw={(cx, { width, height }) => {
        const inset = 7;
        const x = (index: number) => inset + (index / Math.max(1, props.states.length - 1)) * (width - inset * 2);
        const y = (stance: number) => inset + ((1 - stance) / 2) * (height - inset * 2);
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
        props.states.forEach((state, index) =>
          index === 0 ? cx.moveTo(x(0), y(state.stance)) : cx.lineTo(x(index), y(state.stance)),
        );
        cx.stroke();
        props.states.forEach((state, index) => {
          cx.fillStyle = bandColor(bandOf(state.stance));
          cx.beginPath();
          cx.arc(x(index), y(state.stance), index === props.current ? 4.5 : 3, 0, Math.PI * 2);
          cx.fill();
          if (index !== props.current) return;
          cx.strokeStyle = token("foreground");
          cx.lineWidth = 1.5;
          cx.beginPath();
          cx.arc(x(index), y(state.stance), 6, 0, Math.PI * 2);
          cx.stroke();
        });
      }}
    />
  );
}
