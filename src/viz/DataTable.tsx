import { Text, View, type JSX, type ViewRef } from "nsh";
import { Button as BaseButton, Table, TableBody, TableCell, TableHead, TableRow } from "nsh/base";
import { createCuts, Cut, grown } from "../ui";
import { focusRingInside, washTransition } from "../ui/styles";

/** Rows of figures under one line of column names, with a hairline between rows. */
export function DataTable(props: { label: string; children: JSX.Element }) {
  return (
    <Table accessibilityLabel={props.label}>
      <TableBody>{props.children}</TableBody>
    </Table>
  );
}

const line = "flex-row items-center gap-3";

export function TableLine(props: { head?: boolean; children: JSX.Element }) {
  return (
    <TableRow class={`${line} border-b border-border ${props.head ? "" : "py-1.5"}`} style={{ minHeight: grown(props.head ? 28 : 36) }}>
      {props.children}
    </TableRow>
  );
}

/** A row that opens what it is about. */
export function TableLink(props: {
  label: string;
  /** What the cells say, for screen readers, which hear a row that is one button by its name alone. */
  description: string;
  ref?: (row: ViewRef) => void;
  onPress: () => void;
  children: JSX.Element;
}) {
  const cuts = createCuts();
  return (
    <TableRow class="border-b border-border">
      <BaseButton
        ref={(row: ViewRef) => props.ref?.(row)}
        accessibilityLabel={props.label}
        accessibilityDescription={props.description}
        onPress={() => props.onPress()}
        tooltip={cuts.tooltip()}
        onFocusIn={cuts.onFocusIn}
        onFocusOut={cuts.onFocusOut}
        style={{ minHeight: grown(40) }}
        class={`${line} flex-1 py-2 hover:bg-accent active:bg-accent-active ${washTransition} ${focusRingInside}`}
      >
        <cuts.Provider value={cuts.report}>{props.children}</cuts.Provider>
      </BaseButton>
    </TableRow>
  );
}

/** The width of a cell in points at the usual size of text, with which it grows. Without one its `class` says how wide it is. */
const widthOf = (width: number | undefined) => (width === undefined ? undefined : { width: grown(width) });

export function HeadCell(props: { width?: number; class?: string; align?: "left" | "right"; children: string }) {
  return (
    <TableHead class={props.class} style={widthOf(props.width)}>
      <Cut
        class={`text-xs font-semibold text-subtle-foreground ${props.align === "right" ? "text-right" : ""}`}>{props.children}</Cut>
    </TableHead>
  );
}

export function Cell(props: { width?: number; class?: string; align?: "left" | "right"; muted?: boolean; children: JSX.Element }) {
  return (
    <TableCell class={props.class} style={widthOf(props.width)}>
      <Text
        class={`text-sm tabular-nums ${props.muted ? "text-subtle-foreground" : "text-foreground"} ${props.align === "right" ? "text-right" : ""}`}
      >
        {props.children}
      </Text>
    </TableCell>
  );
}

/** A cell that holds more than text. */
export function WideCell(props: { width?: number; class?: string; children: JSX.Element }) {
  return (
    <TableCell class={props.class} style={widthOf(props.width)}>
      <View class="flex-row items-center gap-2">{props.children}</View>
    </TableCell>
  );
}
