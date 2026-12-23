import { Text, View } from "nsh";
import type { OpinionPoint } from "../api/types";
import { captionText, decimal } from "../ui";
import { pointName } from "./format";

/** Where the engine's words for agreement begin, from the lowest: see `docs/metrics.md`. */
export const agreementSteps = [
  { from: 0, word: "Divided" },
  { from: 0.4, word: "Mixed views" },
  { from: 0.6, word: "Broad agreement" },
  { from: 0.8, word: "Strong agreement" },
] as const;

/** What a `ScoreLine` draws for agreement over the points of a run. */
export const agreementLine = (points: readonly OpinionPoint[]) => ({
  values: points.map(({ consensus }) => consensus.score),
  steps: agreementSteps.slice(1).map(({ from }) => from),
  label: `Agreement. ${points.map((point) => `${pointName(point)}: ${point.consensus.score === null ? "None" : decimal(point.consensus.score, 2)}`).join(", ")}`,
});

const DOT = 10;

/** A line from 0 to 1 with a dot at `score`, parted where the word for it changes. The number stands beside it. */
export function AgreementScale(props: { score: number }) {
  return (
    <View
      role="image"
      accessibilityLabel={`${decimal(props.score, 2)} on a scale from 0, far apart, to 1, one shared view`}
      class="gap-1.5"
    >
      <View class="justify-center" style={{ height: DOT }}>
        <View class="flex-row gap-0.5">
          <Each of={[...agreementSteps]} key={({ from }) => from}>
            {(step, index) => (
              <View
                class="h-1 rounded-full bg-track"
                style={{ flexGrow: ((agreementSteps[index() + 1]?.from ?? 1) - step().from) * 100, flexBasis: 0 }}
              />
            )}
          </Each>
        </View>
        <View class="absolute inset-x-0" style={{ height: DOT, marginRight: DOT }}>
          <View
            class="absolute top-0 rounded-full border-2 border-card bg-foreground"
            style={{ width: DOT + 4, height: DOT + 4, marginLeft: -2, marginTop: -2, left: `${Math.max(0, Math.min(1, props.score)) * 100}%` }}
          />
        </View>
      </View>
      <View class="flex-row justify-between">
        <Text class={`${captionText} text-muted-foreground`}>0 far apart</Text>
        <Text class={`${captionText} text-muted-foreground`}>1 one view</Text>
      </View>
    </View>
  );
}
