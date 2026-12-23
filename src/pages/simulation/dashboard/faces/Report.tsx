import { Text, View } from "nsh";
import { captionText } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { type FaceProps, Nothing } from "../parts";
import { reasonFor } from "../readings";

export function ReportFace(props: FaceProps) {
  const report = () => props.results.report;
  const large = () => props.widget.size === "large";
  const findings = () => report()!.findings.slice(0, 5);
  // The findings take a line each, the headline two, and the rest is the summary's.
  const lines = () => {
    const taken = large() ? 44 + findings().length * 23 + 40 : 44;
    return Math.max(2, Math.floor((props.room.height - taken) / 20));
  };
  return (
    <If when={report() !== null} else={<Nothing>{reasonFor("report", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1 justify-between">
        <View class="gap-1.5">
          <Cut class="text-sm font-semibold text-foreground" lines={large() ? 2 : 1}>{report()!.headline}</Cut>
          <Cut class="text-sm leading-5 text-foreground" lines={lines()}>{report()!.summary}</Cut>
        </View>
        <View class="gap-2.5">
          <If when={large()}>
            <View class="gap-1.5 border-t border-border pt-2.5">
              <Each of={findings()} key={(finding) => finding.title}>
                {(finding) => (
                  <View class="flex-row items-center gap-2">
                    <View class="h-px w-2 bg-subtle-foreground" />
                    <Cut class="min-w-0 flex-1 text-sm text-foreground">{finding().title}</Cut>
                  </View>
                )}
              </Each>
            </View>
          </If>
          <Text class={`${captionText} font-medium text-primary`}>Read report</Text>
        </View>
      </View>
    </If>
  );
}

