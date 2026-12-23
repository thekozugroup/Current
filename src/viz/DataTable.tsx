import { Text, View, type JSX } from "nsh";
import { Button as BaseButton, Table, TableBody, TableCell, TableHead, TableRow } from "nsh/base";
import { focusRingInside, washTransition } from "../ui/styles";
import { Cut } from "./Cut";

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
    <TableRow class={`${line} border-border ${props.head ? "min-h-7 border-b" : "min-h-9 border-b py-1.5"}`}>
      {props.children}
    </TableRow>
  );
}

/** A row that opens what it is about. */
export function TableLink(props: { label: string; onPress: () => void; children: JSX.Element }) {
  return (
    <TableRow class="border-b border-border">
      <BaseButton
        accessibilityLabel={props.label}
        onPress={() => props.onPress()}
        class={`${line} min-h-10 flex-1 py-2 hover:bg-accent active:bg-accent-active ${washTransition} ${focusRingInside}`}
      >
        {props.children}
      </BaseButton>
    </TableRow>
  );
}

export function HeadCell(props: { class?: string; align?: "left" | "right"; children: string }) {
  return (
    <TableHead class={props.class}>
      <Cut
        class={`text-xs font-semibold text-subtle-foreground ${props.align === "right" ? "text-right" : ""}`}>{props.children}</Cut>
    </TableHead>
  );
}

export function Cell(props: { class?: string; align?: "left" | "right"; muted?: boolean; children: JSX.Element }) {
  return (
    <TableCell class={props.class}>
      <Text
        class={`text-sm tabular-nums ${props.muted ? "text-subtle-foreground" : "text-foreground"} ${props.align === "right" ? "text-right" : ""}`}
      >
        {props.children}
      </Text>
    </TableCell>
  );
}

/** A cell that holds more than text. */
export function WideCell(props: { class?: string; children: JSX.Element }) {
  return (
    <TableCell class={props.class}>
      <View class="flex-row items-center gap-2">{props.children}</View>
    </TableCell>
  );
}
