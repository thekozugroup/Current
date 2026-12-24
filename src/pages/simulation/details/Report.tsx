import { Text, View } from "nsh";
import { counted, Part, readingWidth } from "../../../ui";
import type { Report } from "../../../api/types";
import { sampleOrigin } from "../words/run";
import { Detail, QuoteText } from "./Detail";

/** Points of a list under a title. */
function Points(props: { title: string; items: string[] }) {
  return (
    <If when={props.items.length > 0}>
      <Part title={props.title}>
        <Each of={props.items}>
          {(item) => (
            <View class="flex-row gap-2.5">
              <View class="mt-2.5 h-px w-2 shrink-0 bg-subtle-foreground" />
              <Text class="flex-1 select-text text-sm leading-5 text-foreground">{item()}</Text>
            </View>
          )}
        </Each>
      </Part>
    </If>
  );
}

/** The written report about the run. */
export function ReportText(props: { report: Report; sample: boolean }) {
  const note = () => {
    if (props.sample) return sampleOrigin;
    const { leftOut } = props.report;
    const gaps = leftOut === 0 ? "" : ` ${counted(leftOut, "sentence was", "sentences were")} left out: ${leftOut === 1 ? "its" : "their"} numbers are not in the results.`;
    return `Written by the model from this run\u2019s numbers and posts.${gaps}`;
  };
  return (
    <Detail note={note()}>
      <View class={`${readingWidth} gap-6`}>
        <View class="gap-2">
          <Text role="header" class="select-text text-base font-semibold text-foreground">{props.report.headline}</Text>
          <Text class="select-text text-sm leading-5 text-foreground">{props.report.summary}</Text>
        </View>
        <Each of={props.report.findings} key={(finding) => finding.title}>
          {(finding) => (
            <View class="gap-2">
              <View class="gap-1">
                <Text role="header" class="select-text text-sm font-semibold text-foreground">
                  {finding().title}
                </Text>
                <If when={finding().detail}>
                  {(detail) => <Text class="select-text text-sm leading-5 text-foreground">{detail()}</Text>}
                </If>
              </View>
              <View class="gap-2.5 border-l border-border pl-3">
                <Each of={finding().evidence.slice(0, 2)}>{(quote) => <QuoteText quote={quote()} />}</Each>
              </View>
            </View>
          )}
        </Each>
        <Points title="Risks" items={props.report.risks} />
        <Points title="Recommendations" items={props.report.recommendations} />
        <If when={props.report.confidenceNote}>
          {(note) => <Text class="select-text text-sm leading-5 text-muted-foreground">{note()}</Text>}
        </If>
      </View>
    </Detail>
  );
}
