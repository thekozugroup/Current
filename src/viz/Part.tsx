import { Text, View, type JSX } from "nsh";

const titles = { page: "text-sm font-semibold text-foreground", panel: "text-xs font-semibold text-muted-foreground" };

/** A named part of a page or a sheet, or of the narrow panel beside the graph. */
export function Part(props: { title: string; in?: keyof typeof titles; children?: JSX.Element }) {
  const place = () => props.in ?? "page";
  return (
    <View class={place() === "panel" ? "gap-2 px-4" : "gap-2.5"}>
      <Text role="header" class={titles[place()]}>{props.title}</Text>
      {props.children}
    </View>
  );
}
