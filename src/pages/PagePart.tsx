import { View, type JSX } from "nsh";
import { goesWithPage } from "../state/arrival";

/**
 * What goes with a change of page or tab, over the whole page. The page takes the focus from it as it does. `heading` names
 * it for those who do not see where they are.
 */
export function PagePart(props: { heading?: string; role?: "tabpanel"; children: JSX.Element }) {
  return (
    <View {...goesWithPage()} role={props.role} class="min-h-0 flex-1">
      <If when={props.heading}>{(heading) => <View role="header" accessibilityLabel={heading()} class="h-px" />}</If>
      {props.children}
    </View>
  );
}
