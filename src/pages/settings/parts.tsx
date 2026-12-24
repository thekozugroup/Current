import { cleanup, Clipboard, signal, Text, View, type JSX } from "nsh";
import { Button, captionText, Spoken } from "../../ui";

/** One setting: its name and what it does at the left, its control at the right. */
export function SettingRow(props: { label: string; hint?: string; children: JSX.Element }) {
  return (
    <View class="min-h-11 flex-row items-center gap-6 border-b border-border py-2.5">
      <View class="min-w-0 flex-1 gap-1">
        <Text class="text-sm text-foreground">{props.label}</Text>
        <If when={!!props.hint}>
          <Text class={`select-text ${captionText} text-subtle-foreground`}>{props.hint}</Text>
        </If>
      </View>
      {props.children}
    </View>
  );
}

/** How long a button says that it copied, in milliseconds: enough for someone who reads slowly or looks away. */
const COPIED_FOR = 5_000;

/** Copies `text` and says so for a moment. */
export function CopyButton(props: { text: string; label?: string; /** What it copies, for screen readers, where the label does not say. */ what?: string }) {
  const copied = signal(false);
  const label = () => (copied() ? "Copied" : (props.label ?? "Copy"));
  let back: number | undefined;
  cleanup(() => clearTimeout(back));
  const copy = async (): Promise<void> => {
    await Clipboard.writeText(props.text);
    copied.set(true);
    clearTimeout(back);
    back = setTimeout(() => copied.set(false), COPIED_FOR);
  };
  return (
    <View>
      <Button label={label()} spokenLabel={props.what && `${label()} ${props.what}`} onPress={() => void copy()} />
      <Spoken text={copied() ? "Copied to the clipboard" : ""} />
    </View>
  );
}

/** Text to paste somewhere else, such as a command, with a button that copies it. */
export function Snippet(props: { title: string; help?: string; text: string; /** What the text is, as the name of its button ends. */ what: string; /** What to mind about it, below. */ note?: string }) {
  return (
    <View class="gap-2">
      <View class="flex-row items-end gap-4">
        <View class="min-w-0 flex-1 gap-1">
          <Text class="text-sm font-medium text-foreground">{props.title}</Text>
          <If when={!!props.help}>
            <Text class={`${captionText} text-subtle-foreground`}>{props.help}</Text>
          </If>
        </View>
        <CopyButton text={props.text} what={props.what} />
      </View>
      <View class="rounded-(--radius-control) border border-border bg-muted px-3 py-2.5">
        <Text class="select-text font-mono text-(length:--text-caption) leading-4.5 text-foreground">{props.text}</Text>
      </View>
      <If when={props.note}>{(note) => <Text class={`${captionText} text-subtle-foreground`}>{note()}</Text>}</If>
    </View>
  );
}
