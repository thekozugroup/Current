import { cleanup, keymap, type ScrollProps, type ScrollRef, type ViewProps } from "nsh";

/** How far an arrow key scrolls, in points, and which part of the view a page key does. As the systems have it. */
const LINE = 40;
const PAGE = 0.875;

/**
 * The keys that scroll a reading without a control in it: the arrows, Page Up and Page Down, Home and End. The systems
 * scroll only what is around the focus or under the pointer. Put `view` on the `Scroll` and `content` on the one view in
 * it. The keys work from `hold` on until `release`, or for as long as the component is there with `always`.
 */
export function createScrollKeys(when: "always" | "held" = "always") {
  let scroll: ScrollRef | undefined;
  let offset = 0;
  let shown = 0;
  let whole = 0;
  let letGo: (() => void)[] = [];
  const to = (y: number, animated = true) => scroll?.scrollTo({ y: Math.max(0, Math.min(y, whole - shown)), animated });
  const release = (): void => {
    for (const unbind of letGo) unbind();
    letGo = [];
  };
  const hold = (): void => {
    release();
    letGo = [
      keymap.bind(
        { down: () => to(offset + LINE, false), up: () => to(offset - LINE, false) },
        { when: "notEditing", repeat: true },
      ),
      keymap.bind(
        { pagedown: () => to(offset + shown * PAGE), pageup: () => to(offset - shown * PAGE), home: () => to(0), end: () => to(whole) },
        { when: "notEditing" },
      ),
    ];
  };
  if (when === "always") hold();
  cleanup(release);
  return {
    view: {
      ref: (view: ScrollRef) => (scroll = view),
      onScroll: ({ offset: { y } }) => (offset = y),
      onLayout: ({ bounds }) => (shown = bounds.size.height),
    } satisfies ScrollProps,
    content: { onLayout: ({ bounds }) => (whole = bounds.size.height) } satisfies ViewProps,
    hold,
    release,
  };
}
