import { signal, Text, View } from "nsh";
import type { Report } from "../../../../api/types";
import { captionText, Cut } from "../../../../ui";
import { reasonFor } from "../../words/run";
import { captionLine, type FaceProps, linesOf, Nothing, readingLine, textLine } from "../parts";

const SHOWN_FINDINGS = 5;
const HEADLINE_GAP = 6;
const FINDING_GAP = 7;
/** The least space under the summary. */
const SUMMARY_GAP = 7;
/** The lines of the headline and of "Read report", with the spaces next to them. */
const ends = (headline: number): number => headline * textLine() + HEADLINE_GAP + SUMMARY_GAP + captionLine();
/** The space over the findings, under the line that parts them from the summary, and under them. */
const LIST_GAP = 10;
const LIST_LINE = 1;

/** The headline and as much of the summary as fits, in a large widget over the findings, with what supports them where there is room. */
function Summary(props: { report: Report; large: boolean; room: FaceProps["room"] }) {
  const findings = () => props.report.findings.slice(0, SHOWN_FINDINGS);
  const drawn = signal<number | null>(null);
  /** The headline comes first, on up to two lines. How many it takes is an estimate until it is drawn. */
  const headline = () => drawn() ?? Math.min(2, linesOf(props.report.headline, props.room.width));
  const list = () => (props.large ? LIST_LINE + 2 * LIST_GAP + findings().length * (textLine() + FINDING_GAP) : 0);
  const lines = () => Math.max(2, Math.floor((props.room.height - ends(headline()) - list()) / readingLine()));
  /** The lines of each finding's support, from what the summary leaves. */
  const support = () => {
    const left = props.room.height - ends(headline()) - list() - Math.min(lines(), linesOf(props.report.summary, props.room.width)) * readingLine();
    return Math.min(2, Math.floor(left / Math.max(1, findings().length) / captionLine()));
  };
  return (
    <View class="flex-1 justify-between">
      <View style={{ gap: HEADLINE_GAP }}>
        <View onLayout={({ bounds }) => drawn.set(bounds.size.height > textLine() * 1.5 ? 2 : 1)}>
          <Cut class="text-sm font-semibold text-foreground" lines={2}>{props.report.headline}</Cut>
        </View>
        <Cut class="text-sm leading-5 text-foreground" lines={lines()}>{props.report.summary}</Cut>
      </View>
      <View style={{ gap: LIST_GAP }}>
        <If when={props.large}>
          <View class="border-t border-border" style={{ gap: FINDING_GAP, paddingTop: LIST_GAP }}>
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
