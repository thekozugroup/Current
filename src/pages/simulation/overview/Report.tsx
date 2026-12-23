import { Text, View } from "nsh";
import type { Report } from "../../../api/types";
import { Detail, QuoteText } from "./Detail";

/** Points of a list under a title. */
function Points(props: { title: string; items: string[] }) {
  return (
    <If when={props.items.length > 0}>
      <View class="gap-2">
        <Text role="header" class="text-sm font-semibold text-foreground">
          {props.title}
        </Text>
        <Each of={props.items}>
          {(item) => (
            <View class="flex-row gap-2.5">
              <View class="mt-2.5 h-px w-2 shrink-0 bg-subtle-foreground" />
              <Text class="flex-1 select-text text-sm leading-5 text-foreground">{item()}</Text>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}

/** The written report about the run. */
export function ReportText(props: { report: Report; sample: boolean }) {
  return (
    <Detail note={props.sample ? "Written by hand, like the rest of this example." : "Written by the model from the numbers and posts above."}>
      <View class="max-w-[640px] gap-6">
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
                <Text class="select-text text-sm leading-5 text-foreground">{finding().detail}</Text>
              </View>
              <View class="gap-2.5 border-l border-border pl-3">
                <Each of={finding().evidence.slice(0, 2)}>{(quote) => <QuoteText quote={quote()} />}</Each>
              </View>
            </View>
          )}
        </Each>
        <Points title="Risks" items={props.report.risks} />
        <Points title="Recommendations" items={props.report.recommendations} />
        <Text class="select-text text-sm leading-5 text-muted-foreground">{props.report.confidenceNote}</Text>
      </View>
    </Detail>
  );
}
