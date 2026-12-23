/** Whose view changed, and how far. */
import type { Band, Graph, MindsChanged } from "../../../api/types";
import { bandNames } from "../../../viz/format";

/** The changes of view that were made, the most common first. */
export const movesOf = ({ flows }: MindsChanged): { name: string; count: number }[] =>
  flows
    .filter(({ from, to, count }) => from !== to && count > 0)
    .sort((a, b) => b.count - a.count)
    .map(({ from, to, count }) => ({ name: `${bandNames[from]} to ${bandNames[to as Band].toLowerCase()}`, count }));

interface Move {
  id: string;
  name: string;
  from: number;
  to: number;
}

/** The people whose view moved most from the first answers to the final poll. */
export function furthest(graph: Graph | null): Move[] {
  const [first, last] = [graph?.frames[0], graph?.frames.at(-1)];
  if (!graph || !first || !last || first === last) return [];
  const start = new Map(first.states.map((state) => [state.agentId, state.stance]));
  const names = new Map(graph.agents.map((agent) => [agent.id, agent.name]));
  return last.states
    .flatMap(({ agentId, stance }) => {
      const from = start.get(agentId);
      // Without a clear view at both ends there is no distance between them.
      return from == null || stance === null || from === stance ? [] : [{ id: agentId, name: names.get(agentId) ?? "", from, to: stance }];
    })
    .sort((a, b) => Math.abs(b.to - b.from) - Math.abs(a.to - a.from))
    .slice(0, 8);
}
