import { Text, View } from "nsh";
import type { Report } from "../../../../api/types";
import { captionText } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { reasonFor } from "../../words/run";
import { CAPTION_LINE, type FaceProps, Nothing, READING_LINE, TEXT_LINE } from "../parts";

const SHOWN_FINDINGS = 5;
/** One line of the headline and "Read report", with the spaces next to them. */
const ENDS = TEXT_LINE + CAPTION_LINE + 13;
/** A finding with the space to the next, and what the list of them takes besides: a line over it and its spaces. */
const FINDING = TEXT_LINE + 7;
const LIST = 24;

/** The headline and as much of the summary as fits, in a large widget over the titles of the findings. */
function Summary(props: { report: Report; large: boolean; height: number }) {
  const findings = () => props.report.findings.slice(0, SHOWN_FINDINGS);
  const lines = () => {
    const taken = ENDS + (props.large ? TEXT_LINE + LIST + findings().length * FINDING : 0);
    return Math.max(2, Math.floor((props.height - taken) / READING_LINE));
  };
  return (
    <View class="flex-1 justify-between">
      <View class="gap-1.5">
        <Cut class="text-sm font-semibold text-foreground" lines={props.large ? 2 : 1}>{props.report.headline}</Cut>
        <Cut class="text-sm leading-5 text-foreground" lines={lines()}>{props.report.summary}</Cut>
      </View>
      <View class="gap-2.5">
        <If when={props.large}>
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
  );
}

export function ReportFace(props: FaceProps) {
  return (
    <If when={props.results.report} else={<Nothing>{reasonFor("report", props.simulation, props.results)}</Nothing>}>
      {(report) => <Summary report={report()} large={props.widget.size === "large"} height={props.room.height} />}
    </If>
  );
}
