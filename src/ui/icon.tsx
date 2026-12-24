import { Icon as BaseIcon } from "nsh-icon";
import { grown } from "./text-size";

/**
 * The app's icon: a Lucide drawing at 16 points with a 1.5 point line, in the text color given by `class`. It grows
 * with the text it stands by, its line too, as Apple's symbols do.
 */
export function Icon(props: { icon: string; size?: number; class?: string; /** Keeps its size, for one inside a mark or a box that does. */ fixed?: boolean; testID?: string; /** What screen readers say for an icon that says something no text beside it does. */ label?: string }) {
  // Lucide draws on a 24 unit grid, so the line is scaled to be 1.5 points at any `size`.
  const size = () => props.size ?? 16;
  return (
    <BaseIcon
      testID={props.testID}
      icon={props.icon}
      label={props.label}
      size={props.fixed ? size() : grown(size())}
      strokeWidth={(1.5 * 24) / size()}
      class={props.class ?? "text-muted-foreground"}
    />
  );
}
