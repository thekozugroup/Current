import { Text, View } from "nsh";
import { captionText } from "../ui";
import type { Band, MindsChanged } from "../api/types";
import { bandNames, bandOrder } from "./format";
import { BandMark } from "./marks";

/** How high the table is: its head of one caption line with a line under it, and a row for each view. */
const HEAD = 20;
const ROW = 24;
export const FLOW_TABLE_HEIGHT = HEAD + ROW * bandOrder.length;

/** How many people went from each view to each other. Those who stayed are on the diagonal. */
export function FlowTable(props: { minds: MindsChanged }) {
  const count = (from: Band, to: Band) => props.minds.flows.find((flow) => flow.from === from && flow.to === to)?.count ?? 0;
  return (
    <View role="table" accessibilityLabel="Views in the first answers, by row, and the latest, by column">
      <View class="flex-row items-center border-b border-border pb-1" style={{ height: HEAD }}>
        <Text class={`${captionText} flex-1 text-muted-foreground`}>First answers</Text>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band) => (
            <View class="w-[66px] flex-row items-center justify-end gap-1">
              <BandMark band={band()} size={8} />
              <Text class={`${captionText} text-muted-foreground`}>{bandNames[band()]}</Text>
            </View>
          )}
        </Each>
      </View>
      <Each of={[...bandOrder]} key={(band) => band}>
        {(from) => (
          <View class="flex-row items-center border-b border-border" style={{ height: ROW }}>
            <View class="flex-1 flex-row items-center gap-1.5">
              <BandMark band={from()} size={8} />
              <Text class="text-sm text-foreground">{bandNames[from()]}</Text>
            </View>
            <Each of={[...bandOrder]} key={(band) => band}>
              {(to) => (
                <Text
                  accessibilityLabel={`${bandNames[from()]} to ${bandNames[to()].toLowerCase()}: ${count(from(), to())}`}
                  class={`w-[66px] text-right text-sm tabular-nums ${from() === to() ? "text-subtle-foreground" : "font-medium text-foreground"}`}
                >
                  {String(count(from(), to()))}
                </Text>
              )}
            </Each>
          </View>
        )}
      </Each>
    </View>
  );
}
