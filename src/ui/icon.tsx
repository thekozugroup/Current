import { Icon as BaseIcon } from "nsh-icon";

/** The app's icon: a Lucide drawing at 16 points with a 1.5 point line, in the text color given by `class`. */
export function Icon(props: { icon: string; size?: number; class?: string; testID?: string; /** What screen readers say for an icon that says something no text beside it does. */ label?: string }) {
  // Lucide draws on a 24 unit grid, so the line is scaled to stay 1.5 points at any size.
  const size = () => props.size ?? 16;
  return (
    <BaseIcon
      testID={props.testID}
      icon={props.icon}
      label={props.label}
      size={size()}
      strokeWidth={(1.5 * 24) / size()}
      class={props.class ?? "text-muted-foreground"}
    />
  );
}
