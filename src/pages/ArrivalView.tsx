import { effect, View, type JSX, type ViewRef } from "nsh";
import { focusRingInside } from "../ui/styles";

/**
 * A page that takes the focus each time `arrivals` counts one more: what led here is gone, so the focus comes here,
 * before all there is on the page. With none it is no stop for the keys.
 */
export function ArrivalView(props: { arrivals: number; label: string; role?: "tabpanel"; children: JSX.Element }) {
  let view: ViewRef | undefined;
  const arrived = () => props.arrivals > 0;
  effect(() => {
    if (props.arrivals > 0) setTimeout(() => view?.focus(), 0);
  });
  return (
    <View
      ref={(own: ViewRef) => (view = own)}
      role={props.role ?? (arrived() ? "group" : undefined)}
      accessibilityLabel={arrived() ? props.label : undefined}
      focusable={arrived() ? true : undefined}
      class={`min-h-0 flex-1 ${arrived() ? focusRingInside : ""}`}
    >
      {props.children}
    </View>
  );
}
