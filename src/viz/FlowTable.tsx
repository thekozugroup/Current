import { Text, View } from "nsh";
import { Table, TableBody, TableCell, TableHead, TableRow } from "nsh/base";
import { captionText, grown } from "../ui";
import type { Band, MindsChanged } from "../api/types";
import { bandNames, bandOrder } from "./format";
import { BandMark } from "./marks";

/** How high the table is: its head of one caption line with a line under it, and a row for each view. */
const headHeight = (): number => grown(20);
const rowHeight = (): number => grown(24);
export const flowTableHeight = (): number => headHeight() + rowHeight() * bandOrder.length;

/** How many people went from each view to each other. Those who stayed are on the diagonal. */
export function FlowTable(props: { minds: MindsChanged }) {
  const count = (from: Band, to: Band) => props.minds.flows.find((flow) => flow.from === from && flow.to === to)?.count ?? 0;
  return (
    <Table accessibilityLabel="Views in the first answers, by row, and the latest, by column">
      <TableBody>
        <TableRow class="flex-row items-center border-b border-border pb-1" style={{ height: headHeight() }}>
          <TableHead class="flex-1">
            <Text class={`${captionText} text-muted-foreground`}>First answers</Text>
          </TableHead>
          <Each of={[...bandOrder]} key={(band) => band}>
            {(band) => (
              <TableHead style={{ width: grown(66) }}>
                <View class="flex-row items-center justify-end gap-1">
                  <BandMark band={band()} size={8} />
                  <Text class={`${captionText} text-muted-foreground`}>{bandNames[band()]}</Text>
                </View>
              </TableHead>
            )}
          </Each>
        </TableRow>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(from) => (
            <TableRow class="flex-row items-center border-b border-border" style={{ height: rowHeight() }}>
              <TableHead class="flex-1">
                <View class="flex-row items-center gap-1.5">
                  <BandMark band={from()} size={8} />
                  <Text class="text-sm text-foreground">{bandNames[from()]}</Text>
                </View>
              </TableHead>
              <Each of={[...bandOrder]} key={(band) => band}>
                {(to) => (
                  <TableCell style={{ width: grown(66) }}>
                    <Text
                      accessibilityLabel={`${bandNames[from()]} to ${bandNames[to()].toLowerCase()}: ${count(from(), to())}`}
                      class={`text-right text-sm tabular-nums ${from() === to() ? "text-subtle-foreground" : "font-medium text-foreground"}`}
                    >
                      {String(count(from(), to()))}
                    </Text>
                  </TableCell>
                )}
              </Each>
            </TableRow>
          )}
        </Each>
      </TableBody>
    </Table>
  );
}
