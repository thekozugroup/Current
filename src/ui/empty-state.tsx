import { Text, View, type JSX } from "nsh";

/** What a page says when it has nothing to show: what will appear here, and the way to fill it. */
export function EmptyState(props: { title: string; message: string; children?: JSX.Element }) {
  return (
    <View class="flex-1 items-center justify-center p-8">
      <View class="max-w-[380px] items-center gap-4 pb-11">
        <View class="items-center gap-1.5">
          <Text role="header" class="text-center text-lg font-semibold text-foreground">
            {props.title}
          </Text>
          <Text class="text-center text-sm leading-5 text-muted-foreground">{props.message}</Text>
        </View>
        <View class="flex-row justify-center">{props.children}</View>
      </View>
    </View>
  );
}
