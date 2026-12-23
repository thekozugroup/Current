/** Who someone has to do with, by name: what the lines of the graph show. */
import type { AgentDetail, Graph, GraphFrame } from "../../../api/types";

export interface Relation {
  label: string;
  names: string[];
}

const some = (relations: Relation[]): Relation[] => relations.filter(({ names }) => names.length > 0);

export const followRelations = ({ following, followers }: AgentDetail): Relation[] =>
  some([
    { label: "Follows", names: following.map(({ name }) => name) },
    { label: "Followed by", names: followers.map(({ name }) => name) },
  ]);

/** What someone did at one point of the run and what others did to them, each name once. */
export function actionRelations({ agents }: Graph, { interactions }: GraphFrame, agentId: string): Relation[] {
  const names = new Map(agents.map(({ id, name }) => [id, name]));
  const between = (kind: GraphFrame["interactions"][number]["kind"], isBy: boolean): string[] => {
    const others = interactions
      .filter((action) => action.kind === kind && (isBy ? action.fromId : action.toId) === agentId)
      .map((action) => names.get(isBy ? action.toId : action.fromId) ?? "");
    return [...new Set(others.filter(Boolean))];
  };
  return some([
    { label: "Replied to", names: between("reply", true) },
    { label: "Agreed with", names: between("agree", true) },
    { label: "Disagreed with", names: between("disagree", true) },
    { label: "Got a reply from", names: between("reply", false) },
    { label: "Got agreement from", names: between("agree", false) },
    { label: "Got disagreement from", names: between("disagree", false) },
  ]);
}
