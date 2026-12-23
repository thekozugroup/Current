import { Text, View } from "nsh";
import { Part, readingWidth } from "../../../ui";
import type { Results } from "../../../api/types";
import { intervalText, isEmpty, nobodyAnswered, pointName, shareText } from "../../../viz/format";
import { StackedBar } from "../../../viz/OpinionChart";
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
    // The doubt over it has said already that there is no result.
    if (isEmpty(latest) && doubtAbout(props.results, null)) return [];
    const found = isEmpty(latest) ? `${nobodyAnswered}.` : `Support: ${shareText(latest)}, ${intervalText(latest)}.`;
    const { change, changeBeyondNoise } = support();
    return change === null ? [found] : [found, sinceFirst(change, changeBeyondNoise)];
  };
  return (
    <Detail>
      <View class="gap-6">
        <If when={props.statement !== ""}>
          <Text class={`${readingWidth} select-text text-sm leading-5 text-foreground`}>{`Statement: \u201c${props.statement}\u201d`}</Text>
        </If>
        <Doubt warning={doubtAbout(props.results, null)} ofEveryone={supportOfEveryone(support().latest, support().responses)} />
        <If when={props.results.opinion.length > 1 && !isEmpty(support().baseline.support)}>
          <Part title="First answers">
            <StackedBar bands={support().baseline} label={barLabel("First answers", support().baseline)} />
          </Part>
        </If>
        <If when={!isEmpty(support().latest.support)}>
          <Part title={lastName()}>
            <StackedBar bands={support().latest} label={barLabel(lastName(), support().latest)} />
          </Part>
        </If>
        <If when={lines().length > 0}><Lines lines={lines()} /></If>
        <ResponseCounts last={support().responses} first={support().baselineResponses} source={props.results.finalSource} as="a position on the statement" doubted={doubtAbout(props.results, null) !== undefined} />
      </View>
    </Detail>
  );
}
