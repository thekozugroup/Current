import { Text, View, type JSX, type ViewRef } from "nsh";
import { X } from "nsh-icon-lucide";
import { Button, controlHeight, IconButton, Notice } from "../../ui";
import { type RowList, undoKey } from "./form";
import type { Uses } from "./setup";

/** A part of the form: a title, one line of help and its inputs. */
export function Section(props: { title: string; help?: string; children: JSX.Element }) {
  return (
    <View class="gap-4 self-stretch">
      <View class="gap-1">
        <Text role="header" class="text-base font-semibold text-foreground">
          {props.title}
        </Text>
        <If when={!!props.help}>
          <Text class="text-sm leading-5 text-muted-foreground">{props.help}</Text>
        </If>
      </View>
      {props.children}
    </View>
  );
}

/** Where the form scrolls to for an input that has a problem. */
export function Anchor(props: { at: (view: ViewRef) => void; children: JSX.Element }) {
  return (
    <View ref={(view: ViewRef) => props.at(view)} class="self-stretch">
      {props.children}
    </View>
  );
}

/** The button that ends a row, with what it removes in its name. */
export function RemoveButton(props: { label: string; onPress: () => void }) {
  return (
    // As high as the field it stands next to, so the two stay level at every text size.
    <View class="justify-center" style={{ height: controlHeight() }}>
      <IconButton icon={X} label={props.label} onPress={() => props.onPress()} />
    </View>
  );
}

/** What was removed from place `at` of a list, with the way back. It stays until the list changes again. */
export function RemovedNotice(props: { setup: Uses<"edits" | "problems">; list: RowList; at: number }) {
  const { setup, list } = props;
  const here = () => {
    const removal = setup.edits.removal(list);
    return removal?.at === props.at ? removal : undefined;
  };
  return (
    <If when={here()}>
      {(removal) => (
        <Notice live center tone="plain" message={`${removal().label} removed.`}>
          <Button ref={setup.problems.input(undoKey(list))} label="Undo" onPress={() => setup.edits.undoRemoval(list)} />
        </Notice>
      )}
    </If>
  );
}

/** What a column of inputs holds, once above its first row. */
export function ColumnLabel(props: { label: string; /** In points. Without one it takes the room that is left. */ width?: number }) {
  return (
    <Text
      class={`text-sm font-medium text-foreground ${props.width === undefined ? "flex-1" : ""}`}
      style={props.width === undefined ? undefined : { width: props.width }}
    >
      {props.label}
    </Text>
  );
}

/** The example a row at a place of a list shows in its empty fields. They start again after the last. */
export const exampleAt = <E extends readonly [unknown, ...unknown[]]>(examples: E, index: number): E[number] =>
  examples[index % examples.length] ?? examples[0];
