import { Text, View } from "nsh";
import type { Results } from "../../../api/types";
import { intervalText, isEmpty, nobodyAnswered, pointName, shareText } from "../../../viz/format";
import { StackedBar } from "../../../viz/OpinionChart";
import { Part } from "../../../viz/Part";
import { readingWidth } from "../../../viz/styles";
import { doubtAbout } from "../words/checks";
import { sinceFirst } from "../words/reading";
import { Detail, Lines } from "./Detail";
import { Doubt, ResponseCounts, supportOfEveryone } from "./Responses";

const barLabel = (name: string, bands: Results["support"]["latest"]): string =>
  `${name}: ${shareText(bands.support)} support, ${shareText(bands.neutral)} neutral, ${shareText(bands.oppose)} oppose`;

/** Support, first and last, with its interval. */
export function Support(props: { results: Results; statement: string }) {
  const support = () => props.results.support;
  const lastName = () => {
    const last = props.results.opinion.at(-1);
    return last ? pointName(last) : "Latest answers";
  };
  const lines = () => {
    const { support: latest } = support().latest;
    const found = isEmpty(latest) ? `${nobodyAnswered}.` : `Support: ${shareText(latest)}, ${intervalText(latest)}.`;
    const { change } = support();
    return change === null ? [found] : [found, `${sinceFirst(change)}.`];
  };
  return (
    <Detail>
      <View class="gap-6">
        <If when={props.statement !== ""}>
          <Text class={`${readingWidth} select-text text-sm leading-5 text-foreground`}>{`Statement: \u201c${props.statement}\u201d`}</Text>
        </If>
        <Doubt warning={doubtAbout(props.results, null)} ofEveryone={supportOfEveryone(support().latest, support().responses)} />
        <If when={props.results.opinion.length > 1}>
          <Part title="First answers">
            <StackedBar bands={support().baseline} label={barLabel("First answers", support().baseline)} />
          </Part>
        </If>
        <Part title={lastName()}>
          <StackedBar bands={support().latest} label={barLabel(lastName(), support().latest)} />
        </Part>
        <Lines lines={lines()} />
        <ResponseCounts last={support().responses} first={support().baselineResponses} source={props.results.finalSource} as="a position on the statement" />
      </View>
    </Detail>
  );
}
