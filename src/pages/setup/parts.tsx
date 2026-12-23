import { Text, View, type JSX, type ViewRef } from "nsh";
import { X } from "nsh-icon-lucide";
import { IconButton, Button, Notice } from "../../ui";
import type { RowList } from "./form";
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
  return <IconButton icon={X} label={props.label} onPress={() => props.onPress()} />;
}

/** What was removed from place `at` of a list, with the way back. It stays until the list changes again. */
export function RemovedNotice(props: { setup: Uses<"edits">; list: RowList; at: number }) {
  const { setup, list } = props;
  const here = () => {
    const removal = setup.edits.removal(list);
    return removal?.at === props.at ? removal : undefined;
  };
  return (
    <If when={here()}>
      {(removal) => (
        <Notice live center tone="plain" message={`${removal().label} removed.`}>
          <Button label="Undo" onPress={() => setup.edits.undoRemoval(list)} />
        </Notice>
      )}
    </If>
  );
}

/** What a column of inputs holds, once above its first row. */
export function ColumnLabel(props: { label: string; class: string }) {
  return <Text class={`text-sm font-medium text-foreground ${props.class}`}>{props.label}</Text>;
}
