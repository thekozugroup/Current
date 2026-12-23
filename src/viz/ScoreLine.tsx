import { Canvas, token } from "nsh";
import { stretches } from "./chart-geometry";

const INSET = 5;

/**
 * A score over the points of a run: from -1 to +1 around a line at zero, or with `steps` from 0 to 1 over a line at
 * zero, with a fainter line where each step begins. Its first and last values are written by it. A point without a value
 * leaves a gap.
 */
export function ScoreLine(props: { values: (number | null)[]; label: string; height: number; steps?: readonly number[] }) {
  // The same distance up and down, so that the line at zero is always in the middle.
  const reach = () => Math.max(0.4, ...props.values.map((value) => Math.abs(value ?? 0)));
  return (
    <Canvas
      role="image"
      accessibilityLabel={props.label}
      class="self-stretch"
      style={{ height: props.height }}
      draw={(cx, { width, height }) => {
        const x = (index: number) => INSET + (index / Math.max(1, props.values.length - 1)) * (width - INSET * 2);
        const { steps } = props;
        const y = (value: number) =>
          steps ? height - INSET - value * (height - INSET * 2) : height / 2 - (value / reach()) * (height / 2 - INSET);
        cx.fillStyle = token("border");
        for (const step of steps ?? []) cx.fillRect(0, y(step) - 0.5, width, 1);
        cx.fillStyle = token("tick");
        cx.fillRect(0, y(0) - 0.5, width, 1);
        cx.strokeStyle = token("subtle-foreground");
        cx.lineWidth = 2;
        cx.lineJoin = "round";
        const valued = stretches(props.values.map((value) => value !== null));
        for (const stretch of valued) {
          cx.beginPath();
          stretch.forEach((index, at) => {
            // A stretch holds only points with a value.
            const to = y(props.values[index] ?? 0);
            if (at === 0) cx.moveTo(x(index), to);
            else cx.lineTo(x(index), to);
          });
          cx.stroke();
        }
        // The ends, and what has nothing beside it to draw a line to.
        const alone = valued.filter((stretch) => stretch.length === 1).flat();
        for (const index of new Set([0, props.values.length - 1, ...alone])) {
          const value = props.values[index];
          if (value === null) continue;
          cx.fillStyle = token("foreground");
          cx.beginPath();
          cx.arc(x(index), y(value), 3.5, 0, Math.PI * 2);
          cx.fill();
        }
      }}
    />
  );
}
