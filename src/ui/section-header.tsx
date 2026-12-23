import { Text, View, type JSX } from "nsh";

/** The name of a group of rows or settings, with an action at its end when it has one. */
export function SectionHeader(props: { title: string; children?: JSX.Element }) {
  return (
    <View class="h-6 flex-row items-center gap-2 self-stretch">
      <Text role="header" class="flex-1 text-xs font-semibold text-muted-foreground">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}
