import { signal, Text, type TextLayoutLine } from "nsh";
import { Tooltip } from "../ui";

/** About how wide a character is, in ems. */
function widthOf(character: string): number {
  if (" .,:;'|!iljI’·".includes(character)) return 0.28;
  if ("ftr()-1“”−/".includes(character)) return 0.41;
  if ("mwMW%@…".includes(character)) return 0.88;
  return /[A-Z0-9+]/.test(character) ? 0.67 : 0.58;
}

/** About how wide a text is at a type size. The runtime measures only what is drawn. */
export const textWidth = (text: string, size: number): number =>
  [...text.trim()].reduce((sum, character) => sum + widthOf(character) * size, 0);

/** How wide a text gets at most. The estimate is a little short for some texts and system fonts. */
export const safeWidth = (text: string, size: number): number => textWidth(text, size) * 1.08;

/**
 * Whether a line was cut. Its `text` is all there was left to show, also when only a part of it was drawn, so
 * a line that is drawn much narrower than its text would be was cut.
 */
export function isCut({ text, bounds, capHeight }: TextLayoutLine): boolean {
  const { width, height } = bounds.size;
  // Capitals of the system fonts are 0.73 em high.
  const size = capHeight > 0 ? capHeight / 0.73 : height / 1.3;
  return textWidth(text, size) > width * 1.06;
}

/** Text of at most `lines` lines, which takes `grow` parts of a row when given. When that cuts it, resting the pointer on it shows all of it. */
export function Cut(props: { children: string; class?: string; lines?: number; grow?: number; role?: "header"; testID?: string }) {
  const cut = signal(false);
  return (
    <Text
      role={props.role}
      testID={props.testID}
      class={props.class}
      style={{ numberOfLines: props.lines ?? 1, ...(props.grow ? { flexGrow: props.grow, flexBasis: 0 } : {}) }}
      tooltip={cut() ? <Tooltip label={props.children} placement="top" /> : undefined}
      onTextLayout={({ lines }) => {
        const last = lines.at(-1);
        cut.set(last !== undefined && isCut(last));
      }}
    >
      {props.children}
    </Text>
  );
}
