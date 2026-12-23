import { Text, View } from "nsh";
import type { Report } from "../../../../api/types";
import { captionText, Cut } from "../../../../ui";
import { reasonFor } from "../../words/run";
import { captionLine, type FaceProps, linesOf, Nothing, readingLine, textLine } from "../parts";

const SHOWN_FINDINGS = 5;
/** One line of the headline and "Read report", with the spaces next to them. */
const ends = (): number => textLine() + captionLine() + 13;
/** What the list of findings takes besides them: a line over it and its spaces. */
const LIST = 24;
const FINDING_GAP = 7;

/** The headline and as much of the summary as fits, in a large widget over the findings, with what supports them where there is room. */
function Summary(props: { report: Report; large: boolean; room: FaceProps["room"] }) {
  const findings = () => props.report.findings.slice(0, SHOWN_FINDINGS);
  const list = () => (props.large ? textLine() + LIST + findings().length * (textLine() + FINDING_GAP) : 0);
  const lines = () => Math.max(2, Math.floor((props.room.height - ends() - list()) / readingLine()));
  /** The lines of each finding's support, from what the summary leaves. */
  const support = () => {
    const left = props.room.height - ends() - list() - Math.min(lines(), linesOf(props.report.summary, props.room.width)) * readingLine();
    return Math.min(2, Math.floor(left / Math.max(1, findings().length) / captionLine()));
  };
  return (
    <View class="flex-1 justify-between">
      <View class="gap-1.5">
        <Cut class="text-sm font-semibold text-foreground" lines={props.large ? 2 : 1}>{props.report.headline}</Cut>
        <Cut class="text-sm leading-5 text-foreground" lines={lines()}>{props.report.summary}</Cut>
      </View>
      <View class="gap-2.5">
        <If when={props.large}>
          <View class="border-t border-border pt-2.5" style={{ gap: FINDING_GAP }}>
            <Each of={findings()} key={(finding) => finding.title}>
              {(finding) => (
                <View>
                  <Cut class="text-sm font-medium text-foreground">{finding().title}</Cut>
                  <If when={support() > 0 && finding().detail !== ""}>
                    <Cut class={`${captionText} text-muted-foreground`} lines={support()}>{finding().detail}</Cut>
                  </If>
                </View>
              )}
            </Each>
          </View>
        </If>
        <Text class={`${captionText} font-medium text-control`}>Read report</Text>
      </View>
    </View>
  );
}

export function ReportFace(props: FaceProps) {
  return (
    <If when={props.results.report} else={<Nothing>{reasonFor("report", props.simulation, props.results)}</Nothing>}>
      {(report) => <Summary report={report()} large={props.widget.size === "large"} room={props.room} />}
    </If>
  );
}
