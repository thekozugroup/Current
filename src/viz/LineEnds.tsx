import { Text, View } from "nsh";
import type { OpinionPoint } from "../api/types";
import { captionText, grown } from "../ui";
import { pointName } from "./format";

/** Two caption lines. */
export const lineEndsHeight = (): number => grown(30);

/** The first and the last value of a line over the run, under its ends. */
export function LineEnds(props: { points: OpinionPoint[]; text: (point: OpinionPoint) => string }) {
  return (
    <View class="flex-row justify-between gap-2">
      <Each of={[props.points[0], ...props.points.slice(-1)]} key={(_, index) => index}>
        {(point, index) => (
          <View class={index() === 0 ? "" : "items-end"}>
            <Text class={`${captionText} font-medium tabular-nums text-foreground`}>{props.text(point())}</Text>
            <Text class={`${captionText} text-muted-foreground`}>{pointName(point())}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}
