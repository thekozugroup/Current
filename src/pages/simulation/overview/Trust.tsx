import { Text, View } from "nsh";
import { TriangleAlert } from "nsh-icon-lucide";
import type { Report, Results, Warning } from "../../../api/types";
import { Icon } from "../../../ui";
import { DataTable, TableLine } from "../../../viz/DataTable";
import { counted } from "../../../viz/format";
import { checksOf, readTrust } from "../dashboard/readings";
import { Detail, QuoteText } from "./Detail";

function WarningLine(props: { warning: Warning }) {
  return (
    <View class="flex-row gap-2.5">
      <View class="pt-[3px]">
        <Icon icon={TriangleAlert} size={14} class="text-warning" />
      </View>
      <Text class="flex-1 select-text text-sm leading-5 text-foreground">{props.warning.message}</Text>
    </View>
  );
}

/** The overall reading. The warnings follow it one by one. */
function verdict(results: Results): string {
  const { word, reason } = readTrust(results);
  const { length } = results.reliability.warnings;
  return `${word}: ${length === 0 ? reason : counted(length, "thing", "things")}${length === 0 ? "." : " to be careful about."}`;
}

/** What stands behind the numbers, and what to be careful about. */
export function Trust(props: { results: Results; sample: boolean }) {
  return (
    <Detail>
      <View class="gap-4">
        <Text class="text-sm font-medium text-foreground">
          {verdict(props.results)}
        </Text>
        <If when={props.results.reliability.warnings.length > 0}>
          <View class="gap-2">
            <Each of={props.results.reliability.warnings} key={(warning) => warning.kind}>
              {(warning) => <WarningLine warning={warning()} />}
            </Each>
          </View>
        </If>
        <DataTable label="What was checked">
          <Each of={checksOf(props.results, props.sample)} key={(check) => check.name}>
            {(check) => (
              <TableLine>
                <View class="min-w-0 flex-1 gap-0.5">
                  <Text class="text-sm text-foreground">{check().name}</Text>
                  <Text class="text-[12px] leading-[15px] text-muted-foreground">{check().why}</Text>
                </View>
                <Text class="text-sm font-medium tabular-nums text-foreground">{check().value}</Text>
              </TableLine>
            )}
          </Each>
        </DataTable>
        <Text class="select-text text-sm leading-5 text-muted-foreground">{props.results.reliability.caveat}</Text>
      </View>
    </Detail>
  );
}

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
              <View class="mt-[9px] h-px w-2 shrink-0 bg-subtle-foreground" />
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
                <Text role="header" class="select-text text-sm font-semibold leading-[18px] text-foreground">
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
