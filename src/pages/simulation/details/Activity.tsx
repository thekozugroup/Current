import type { Results } from "../../../api/types";
import { percent } from "../../../ui";
import { ActivityChart } from "../../../viz/ActivityChart";
import { Absent, Detail } from "./Detail";

/** How much people did in each round. */
export function Activity(props: { results: Results; missing: string }) {
  const engagement = () => props.results.engagement;
  const firstAnswers = () => engagement().posts - engagement().rounds.reduce((sum, round) => sum + round.posts, 0);
  const notes = () => {
    const lines: string[] = [];
    const { participation } = engagement();
    if (participation !== null) {
      lines.push(`${percent(participation)} of the people active in a round posted, replied or reacted, on average.`);
    }
    if (firstAnswers() > 0) lines.push("First answers are not counted.");
    return lines.join(" ");
  };
  return (
    <If when={engagement().rounds.length > 0} else={<Absent>{props.missing}</Absent>}>
      <Detail note={notes()}>
        <ActivityChart rounds={engagement().rounds} />
      </Detail>
    </If>
  );
}
