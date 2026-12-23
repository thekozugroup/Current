/** About as many characters as a narrow sidebar shows of a name. */
const ALWAYS_SHOWN = 14;
/** The longest end that leaves room for a start before it. */
const LONGEST_END = 14;

/**
 * A simulation's name in two parts, for a row that cuts the first and keeps the second: "Close the str… at weekends".
 * Only a name that starts like another one has a second part, as only its end tells the two apart. The end starts at a
 * word, where the names differ or later. `null` when the name is cut at its end like any other.
 */
export function partsOfName(name: string, others: readonly string[]): { start: string; end: string } | null {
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
