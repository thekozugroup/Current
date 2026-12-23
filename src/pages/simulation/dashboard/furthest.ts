import type { Graph } from "../../../api/types";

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
