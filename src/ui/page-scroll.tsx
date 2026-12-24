import { Scroll, signal, View, type JSX, type ScrollRef } from "nsh";
import { createScrollKeys } from "./scroll-keys";

/** The column a page of text or fields reads in, 640 points between its margins. `class` sets what is inside it. */
export function Column(props: { class?: string; testID?: string; children: JSX.Element }) {
  return <View testID={props.testID} class={`mx-auto w-[688px] max-w-full px-6 ${props.class ?? ""}`}>{props.children}</View>;
}

/** A page's content under the title bar. A line parts the two once content has gone beneath it. */
export function PageScroll(props: {
  children: JSX.Element;
  onScroll?: (offset: number) => void;
  ref?: (scroll: ScrollRef) => void;
  testID?: string;
  /** Says that nothing on the page takes the arrow keys, as on one that is only read, so that they scroll it. */
  byKey?: boolean;
}) {
  const under = signal(false);
  const keys = props.byKey ? createScrollKeys() : null;
  return (
    <View class="min-h-0 flex-1">
      <Scroll
        testID={props.testID}
        ref={(view: ScrollRef) => {
          keys?.view.ref(view);
          props.ref?.(view);
        }}
        onLayout={(event) => keys?.view.onLayout(event)}
        onScroll={(event) => {
          const { offset } = event;
          keys?.view.onScroll(event);
          under.set(offset.y > 0);
          props.onScroll?.(offset.y);
        }}
        class="flex-1"
      >
        <View {...keys?.content}>{props.children}</View>
      </Scroll>
      <If when={under()}>
        <View testID="scroll-edge" class="absolute inset-x-0 top-0 h-px bg-border" style={{ pointerEvents: "none" }} />
      </If>
    </View>
  );
}
