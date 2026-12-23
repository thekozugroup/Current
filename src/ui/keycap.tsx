import { keymap, Text } from "nsh";

/** A shortcut as the platform writes it, such as ⌘N or Ctrl+N. */
export function Keycap(props: { keys: string; class?: string }) {
  return <Text class={`text-xs ${props.class ?? "text-subtle-foreground"}`}>{keymap.label(props.keys)}</Text>;
}
