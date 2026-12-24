import { textWidth } from "../ui/cut";

/** How wide a space is, in ems. The estimate leaves out those at the ends of a text. */
const SPACE = 0.28;
/** About as many characters as a narrow sidebar shows of a name. */
const ALWAYS_SHOWN = 14;
/** The longest end that leaves room for a start before it. */
const LONGEST_END = 14;

/** A name of which only the start is cut. */
export interface NameParts {
  start: string;
  end: string;
}

/**
 * A simulation's name in two parts, for a row that cuts the first and keeps the second: "Close the str… at weekends".
 * Only a name that starts like another one has a second part, as only its end tells the two apart. The end starts at a
 * word, where the names differ or later. `null` when the name is cut at its end like any other.
 */
export function partsOfName(name: string, others: readonly string[]): NameParts | null {
  const alike = others.filter((other) => other !== name && other.slice(0, ALWAYS_SHOWN) === name.slice(0, ALWAYS_SHOWN));
  if (alike.length === 0) return null;
  const shared = Math.min(
    ...alike.map((other) => {
      let same = 0;
      while (same < name.length && name[same] === other[same]) same += 1;
      return same;
    }),
  );
  let at = name.lastIndexOf(" ", shared);
  while (at !== -1 && name.length - at - 1 > LONGEST_END) at = name.indexOf(" ", at + 1);
  return at <= 0 || at === name.length - 1 ? null : { start: name.slice(0, at), end: name.slice(at + 1) };
}

/** How far the estimated width of a text can be from the drawn one, either way. */
const UNSURE = 0.2;

/** What a row can show of a name in two parts. */
export interface NameForms {
  /** The forms that may or may not fit, the longest first. Only the drawn text tells which do. */
  unsure: string[];
  /** The longest form that fits for certain, for when none of these does. */
  sure: string;
}

/**
 * The forms of a name in `room` points: the whole one, and shorter ones that lose letters of the start only. `size` is
 * that of the type. Few are unsure however long the name is, as each of them has to be laid out.
 */
export function formsFor(name: string, { start, end }: NameParts, room: number, size: number): NameForms {
  const letters = [...start];
  const tail = textWidth(`… ${end}`, size);
  const fitting = (width: number): "yes" | "no" | "unsure" =>
    width * (1 + UNSURE) <= room ? "yes" : width * (1 - UNSURE) > room ? "no" : "unsure";
  const whole = fitting(textWidth(name, size));
  if (whole === "yes") return { unsure: [], sure: name };
  const unsure = whole === "unsure" ? [name] : [];
  let sure = `${letters[0]}… ${end}`;
  const shorter: string[] = [];
  let width = tail;
  let kept = "";
  for (const letter of letters.slice(0, -1)) {
    kept += letter;
    width += textWidth(letter, size) || SPACE * size;
    const fits = fitting(width);
    if (fits === "no") break;
    if (letter === " ") continue;
    const form = `${kept}… ${end}`;
    if (fits === "yes") sure = form;
    else shorter.push(form);
  }
  return { unsure: [...unsure, ...shorter.reverse()], sure };
}

/** The names of a space that have two parts, with them. Each is compared only with those that start like it. */
export function partsInSpace(names: readonly string[]): ReadonlyMap<string, NameParts> {
  const alike = new Map<string, string[]>();
  for (const name of new Set(names)) {
    const start = name.slice(0, ALWAYS_SHOWN);
    alike.set(start, [...(alike.get(start) ?? []), name]);
  }
  const parts = new Map<string, NameParts>();
  for (const group of alike.values()) {
    for (const name of group) {
      const found = partsOfName(name, group);
      if (found) parts.set(name, found);
    }
  }
  return parts;
}
