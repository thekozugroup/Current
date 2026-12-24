import { computed } from "nsh";
import type { SimulationSummary, Space } from "../api/types";
import { simulations, spaces } from "../state/library";
import { partsInSpace, type NameParts } from "./names";

/** What the tree itself shows of a simulation. All else is its row's own. */
interface Named {
  id: string;
  name: string;
}

const sameNames = (a: readonly Named[] | undefined, b: readonly Named[]): boolean =>
  a !== undefined && a.length === b.length && a.every(({ id, name }, at) => id === b[at]?.id && name === b[at]?.name);

/**
 * What the rows of the sidebar are made of. The lists change every two seconds during a run, as a rule by the progress of
 * one simulation. So each list is gone through once for all rows, and what is made from names is made anew only for a
 * space whose names, or their order, changed.
 */
export function createTreeRows(split: typeof partsInSpace = partsInSpace) {
  const spacesById = computed(() => new Map(spaces().map((one) => [one.id, one])));
  const simulationsById = computed(() => new Map(simulations().map((one) => [one.id, one])));

  let before: ReadonlyMap<string, readonly Named[]> = new Map();
  /** The names in each space. The same list as before for a space without news, and the same map when none has any. */
  const names = computed(() => {
    const now = new Map<string, Named[]>();
    for (const { id, name, spaceId } of simulations()) {
      const own = now.get(spaceId);
      if (own) own.push({ id, name });
      else now.set(spaceId, [{ id, name }]);
    }
    const next = new Map([...now].map(([id, own]): [string, readonly Named[]] => {
      const old = before.get(id);
      return [id, old && sameNames(old, own) ? old : own];
    }));
    if (next.size !== before.size || [...next].some(([id, own]) => before.get(id) !== own)) before = next;
    return before;
  });

  /** The parts of the names in a space, by the list they were made from. */
  const made = new WeakMap<readonly Named[], ReadonlyMap<string, NameParts>>();
  const partsOf = (own: readonly Named[]): ReadonlyMap<string, NameParts> => {
    const known = made.get(own) ?? split(own.map(({ name }) => name));
    made.set(own, known);
    return known;
  };

  return {
    space: (id: string): Space | undefined => spacesById().get(id),
    simulation: (id: string): SimulationSummary | undefined => simulationsById().get(id),
    /** The simulations of a space, for the tree. */
    namesIn: (spaceId: string): readonly Named[] => names().get(spaceId) ?? [],
    /** The parts of a simulation's name, or `null` when it is cut like any other. */
    parts: (spaceId: string, name: string): NameParts | null => {
      const own = names().get(spaceId);
      return (own && partsOf(own).get(name)) ?? null;
    },
  };
}
