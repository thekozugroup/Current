import { cleanup, context, inputModality, signal, Text, untracked, View, type JSX, type TextLayoutLine } from "nsh";
import { focusRing } from "./styles";
import { textSize } from "./text-size";
import { Tooltip } from "./tooltip";

/** About how wide a character is, in ems. */
function widthOf(character: string): number {
  if (" .,:;'|!iljI’·".includes(character)) return 0.28;
  if ("ftr()-1“”−/".includes(character)) return 0.41;
  if ("mwMW%@…".includes(character)) return 0.88;
  return /[A-Z0-9+]/.test(character) ? 0.67 : 0.58;
}

const estimate = (text: string, size: number): number => [...text.trim()].reduce((sum, character) => sum + widthOf(character) * size, 0);

/** How much wider than the estimate the font of a system is at most. */
const WIDEST = 1.08;
/** How much wider than the estimate this system's font is, as `FontWidth` found it. */
const wider = signal(1);
const SAMPLE = "How would people answer this question at first?";

/** A text that is laid out only to find out how wide it is, neither seen nor heard. Its children are `absolute`. */
export function Unseen(props: { children: JSX.Element }) {
  return (
    <View class="absolute size-0 overflow-hidden opacity-0" accessibilityElementsHidden importantForAccessibility="no-hide-descendants">
      {props.children}
    </View>
  );
}

/** Learns how wide this system's font is, from a line that nobody sees. Once in the app. */
export function FontWidth() {
  return (
    <Unseen>
      {/* Room for all of it, so that its box is as wide as the text. */}
      <View class="absolute flex-row" style={{ width: 1000 }}>
        <Text
          class="shrink-0 text-sm"
          style={{ numberOfLines: 1 }}
          onLayout={({ bounds }) => wider.set(Math.min(WIDEST, Math.max(1, bounds.size.width / estimate(SAMPLE, textSize()))))}
        >
          {SAMPLE}
        </Text>
      </View>
    </Unseen>
  );
}

/** About how wide a text is at a type size. The runtime measures only what is drawn. */
export const textWidth = (text: string, size: number): number => estimate(text, size) * wider();

/** How wide a text gets at most. The estimate is a little short for some texts and system fonts. */
export const safeWidth = (text: string, size: number): number => estimate(text, size) * WIDEST;

/**
 * Whether a line was cut. Its `text` is all there was left to show, also when only a part of it was drawn, so
 * a line that is drawn much narrower than its text would be was cut.
 */
function isCut({ text, bounds, capHeight }: TextLayoutLine): boolean {
  const { width, height } = bounds.size;
  // Capitals of the system fonts are 0.73 em high.
  const size = capHeight > 0 ? capHeight / 0.73 : height / 1.3;
  return textWidth(text, size) > width * 1.06;
}

/** Whether the keyboard brought the focus to a control, and the handlers for the control that find it out. */
function createFocused() {
  const focused = signal(false);
  return {
    focused: (): boolean => focused(),
    onFocusIn: (): void => focused.set(untracked(inputModality) === "keyboard"),
    onFocusOut: (): void => focused.set(false),
  };
}

/** What a control does with the texts inside it that were cut. `null` says that this one no longer is. */
type Report = (key: object, text: string | null) => void;
const Holder = context<Report | null>(null);

/**
 * For a control with `Cut` inside: the keyboard rests on the control, not on a text in it, so the control tells what
 * was cut. Put `Provider` around its content, and `tooltip={cuts.tooltip()}`, `onFocusIn={cuts.onFocusIn}` and
 * `onFocusOut={cuts.onFocusOut}` on it.
 */
export function createCuts() {
  const cuts = signal<ReadonlyMap<object, string>>(new Map());
  const report: Report = (key, text) => {
    if ((cuts().get(key) ?? null) === text) return;
    const next = new Map(cuts());
    if (text === null) next.delete(key);
    else next.set(key, text);
    cuts.set(next);
  };
  const texts = (): string => [...cuts().values()].join("\n");
  const { focused, onFocusIn, onFocusOut } = createFocused();
  return {
    Provider: Holder.Provider,
    report,
    texts,
    tooltip: () => (texts() ? <Tooltip label={texts()} focused={focused()} /> : undefined),
    onFocusIn,
    onFocusOut,
  };
}

/**
 * Text of at most `lines` lines, which takes `grow` parts of a row when given. When that cuts it, resting the pointer
 * on it shows all of it, and so does the keyboard: on the control around it that has `createCuts`, or on the text
 * itself with `stop`.
 */
export function Cut(props: {
  children: string;
  class?: string;
  lines?: number;
  grow?: number;
  /** Makes the text a stop of the Tab key while it is cut. For one that no control holds. */
  stop?: boolean;
  /** All of the text, where `children` is only the first part of it or a shorter form of it. */
  whole?: string;
  /** Says that `children` was made shorter than `whole` before it came here. */
  shortened?: boolean;
  role?: "header";
  testID?: string;
}) {
  const cut = signal(false);
  const whole = () => props.whole ?? props.children;
  const report = Holder();
  const key = {};
  const { focused, onFocusIn, onFocusOut } = createFocused();
  cleanup(() => report?.(key, null));
  return (
    <Text
      role={props.role}
      testID={props.testID}
      class={`${props.class ?? ""} ${props.stop ? `rounded-(--radius-tick) ${focusRing}` : ""}`}
      focusable={props.stop ? cut() : undefined}
      style={{
        numberOfLines: props.lines ?? 1,
        ...(props.grow ? { flexGrow: props.grow, flexBasis: 0 } : {}),
      }}
      tooltip={cut() && !report ? <Tooltip label={whole()} placement="top" focused={focused()} /> : undefined}
      onFocusIn={onFocusIn}
      onFocusOut={onFocusOut}
      onTextLayout={({ lines }) => {
        const last = lines.at(-1);
        cut.set(props.shortened === true || (last !== undefined && isCut(last)));
        report?.(key, cut() ? whole() : null);
      }}
    >
      {props.children}
    </Text>
  );
}
