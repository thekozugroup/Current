import { signal, Text, View, type JSX, type ViewRef } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { exportSimulation } from "../../../state/simulation-actions";
import { decimal, Dialog, Disclosure, readingWidth, signed, WebLink } from "../../../ui";
import { RESPONSE_WEIGHTS, STANCE_LIMIT } from "../../../viz/limits";
import { METRICS_GUIDE } from "../../settings/links";
import { Activity } from "../details/Activity";
import { Agreement, AgreementWords } from "../details/Agreement";
import { Changed } from "../details/Changed";
import { Checks } from "../details/Checks";
import { Decisions } from "../details/Decisions";
import { Absent } from "../details/Detail";
import { Opinion } from "../details/Opinion";
import { Posts } from "../details/Posts";
import { ReportText } from "../details/Report";
import { RunDetails } from "../details/RunDetails";
import { Segments } from "../details/Segments";
import { Sentiment, SentimentPoints } from "../details/Sentiment";
import { Support } from "../details/Support";
import { Themes } from "../details/Themes";
import { Tone } from "../details/Tone";
import { Voices } from "../details/Voices";
import type { RunStore } from "../run-store";
import { asOf, reasonFor } from "../words/run";
import { kindName, type Widget, type WidgetKind } from "./layout";
import { revealSoon } from "./reveal";

const { reply, agree, disagree } = RESPONSE_WEIGHTS;
const responseWeights = `A reply counts ${reply}, an agreement ${agree} and a disagreement ${decimal(disagree, 1)}.`;

/** How a number is measured, where its detail does not say so already. `docs/metrics.md` has all of it. */
const measures: Partial<Record<WidgetKind, string>> = {
  support:
    `People whose view is above ${signed(STANCE_LIMIT, 1)}, from \u22121 (strongly oppose) to +1 (strongly support). The interval reflects the number of people only.`,
  sentiment: "The mean of how people feel, from \u22121 to +1. It can differ from whether they support the statement.",
  agreement: "Agreement is 1 minus the standard deviation of people\u2019s views, which run from \u22121 to +1.",
  changed:
    "People whose final view differs from their first, out of those who gave both. Answer noise is how many changed with no discussion in between.",
  opinion: "A person who was not active in a round keeps their last view.",
  decisions: "Answers come from the final poll. The model groups open answers by what they say.",
  themes:
    "The share is how many of the people who posted wrote about a theme. The lean is their mean view. The model names the themes.",
  tone: "The share of people who reported each emotion as their main one.",
  voices: `${responseWeights} The share is out of everyone\u2019s total.`,
  posts: `After the first three, posts are ordered by responses. ${responseWeights}`,
  trust: "The checks look at how the run went. They cannot tell whether real people would answer the same.",
  run: "Calls and tokens are as the endpoint reported them.",
};

/** The kinds of widget that draw from the results. Run details are there without any. */
type CountedKind = Exclude<WidgetKind, "run">;
const countedOf = ({ kind, ...widget }: Widget): (Widget & { kind: CountedKind }) | null => (kind === "run" ? null : { ...widget, kind });

/** How the widget's number is measured, closed until someone asks. */
function Measured(props: { kind: WidgetKind; text: string; results: Results | null }) {
  const open = signal(false);
  let end: ViewRef | null = null;
  return (
    <Disclosure
      title="How this is measured"
      size="field"
      open={open()}
      onChange={(next) => {
        open.set(next);
        // It stands at the end of the sheet, so what it opens to would be out of view.
        if (next) revealSoon(() => end);
      }}
      content={
        <View ref={(view: ViewRef) => (end = view)} class="gap-4 pb-3 pl-6 pt-2">
          <Text class={`${readingWidth} select-text text-sm leading-5 text-muted-foreground`}>{props.text}</Text>
          <If when={props.kind === "agreement" ? props.results : null}>{(results) => <AgreementWords results={results()} />}</If>
          <If when={props.kind === "sentiment" ? props.results : null}>{(results) => <SentimentPoints results={results()} />}</If>
          <WebLink label="How the numbers are calculated" url={METRICS_GUIDE} />
        </View>
      }
    />
  );
}

/** What the results have on a widget's subject. */
function Content(props: {
  widget: Widget & { kind: CountedKind };
  simulation: Simulation;
  results: Results;
  run: RunStore;
  onShowPosts: (themeId: string) => void;
  onShowPerson: (agentId: string) => void;
}) {
  const running = () => props.simulation.status === "running";
  const missing = () => reasonFor(props.widget.kind, props.simulation, props.results);
  const { kind } = props.widget;
  const content: Record<CountedKind, () => JSX.Element> = {
    support: () => <Support results={props.results} statement={props.simulation.proposition} />,
    sentiment: () => <Sentiment results={props.results} />,
    agreement: () => <Agreement results={props.results} />,
    changed: () => <Changed results={props.results} run={props.run} missing={missing()} onShowPerson={props.onShowPerson} />,
    opinion: () => <Opinion results={props.results} />,
    decisions: () => <Decisions results={props.results} running={running()} outcome={props.widget.outcome} />,
    themes: () => <Themes results={props.results} running={running()} onShowPosts={props.onShowPosts} />,
    tone: () => <Tone results={props.results} />,
    segments: () => <Segments results={props.results} />,
    voices: () => <Voices results={props.results} missing={missing()} onShowPerson={props.onShowPerson} />,
    posts: () => <Posts posts={props.results.notablePosts} missing={missing()} onShowPerson={props.onShowPerson} />,
    activity: () => <Activity results={props.results} missing={missing()} />,
    trust: () => <Checks results={props.results} simulation={props.simulation} />,
    report: () => (
      <If when={props.results.report} else={<Absent>{missing()}</Absent>}>
        {(report) => <ReportText report={report()} sample={props.simulation.sample} />}
      </If>
    ),
  };
  return <>{content[kind]()}</>;
}

/** Everything a widget has, in a sheet over the dashboard. Return and Escape close it. */
export function WidgetDetail(props: {
  widget: Widget | null;
  simulation: Simulation;
  results: Results | null;
  run: RunStore;
  onClose: () => void;
  onShowPosts: (themeId: string) => void;
  onShowPerson: (agentId: string) => void;
}) {
  const now = () => (props.widget ? asOf(props.simulation, props.results) : null);
  /** An example has no calls to count. */
  const measuredBy = (kind: WidgetKind) => (kind === "run" && props.simulation.sample ? undefined : measures[kind]);
  const canExport = () => props.widget?.kind === "report" && props.results?.report != null;
  return (
    <Dialog
      open={props.widget !== null}
      onClose={() => props.onClose()}
      title={props.widget ? kindName(props.widget.kind) : ""}
      message={now() ?? undefined}
      action="Done"
      onAction={() => props.onClose()}
      cancel={null}
      alternative={
        canExport() ? { label: "Export report…", onPress: () => void exportSimulation(props.simulation.id, "markdown") } : undefined
      }
      size="wide"
      testID="widget-detail"
    >
      <If when={props.widget}>
        {(widget) => (
          <View class="@container gap-6">
            <If when={countedOf(widget())} else={<RunDetails simulation={props.simulation} plannedCalls={props.run.plannedCalls()} />}>
              {(widget) => (
                <If when={props.results} else={<Absent>{reasonFor(widget().kind, props.simulation, null)}</Absent>}>
                  {(results) => (
                    <Content
                      widget={widget()}
                      simulation={props.simulation}
                      results={results()}
                      run={props.run}
                      onShowPosts={props.onShowPosts}
                      onShowPerson={props.onShowPerson}
                    />
                  )}
                </If>
              )}
            </If>
            <If when={measuredBy(widget().kind)}>
              {(text) => <Measured kind={widget().kind} text={text()} results={props.results} />}
            </If>
          </View>
        )}
      </If>
    </Dialog>
  );
}
