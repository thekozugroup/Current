import { Text, View, type JSX, type ViewRef } from "nsh";
import { X } from "nsh-icon-lucide";
import { IconButton } from "../../ui";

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

/** What a column of inputs holds, once above its first row. */
export function ColumnLabel(props: { label: string; class: string }) {
  return <Text class={`text-sm font-medium text-foreground ${props.class}`}>{props.label}</Text>;
}
