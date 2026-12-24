import { signal, View, type JSX, type ViewRef } from "nsh";
import { onPageFocus } from "../state/arrival";
import { focusRingInside } from "../ui/styles";

/**
 * The page on screen, whichever it is. It takes the focus from what is gone with the last one, before all there is on it.
 * Until then it is no stop for the keys. Its role never changes: on Linux the view is taken out of the window for that, and
 * loses the focus.
 */
export function PageView(props: { label: string; children: JSX.Element }) {
  let view: ViewRef | undefined;
  const arrived = signal(false);
  onPageFocus(async (taken) => {
    // macOS gives a field that asks for the focus its own at the next frame. The answer to a measure comes after word of it.
    await new Promise((next) => requestAnimationFrame(next));
    await view?.measure();
    if (taken()) return;
    arrived.set(true);
    setTimeout(() => {
      if (!taken()) view?.focus();
    }, 0);
  });
  return (
    <View
      ref={(own: ViewRef) => (view = own)}
      role="group"
      accessibilityLabel={props.label}
      focusable={arrived() ? true : undefined}
      class={`min-h-0 flex-1 ${arrived() ? focusRingInside : ""}`}
    >
      {props.children}
    </View>
  );
}
