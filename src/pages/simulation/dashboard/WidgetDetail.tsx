import { Text, View, type JSX } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { exportSimulation } from "../../../state/simulation-actions";
import { captionText, Dialog } from "../../../ui";
import { Decisions } from "../overview/Decisions";
import { Absent } from "../overview/Detail";
import { Activity, Segments, Voices } from "../overview/Groups";
import { Agreement } from "../overview/Agreement";
import { Checks } from "../overview/Checks";
import { Changed, Posts, RunDetails, Sentiment, Support } from "../overview/Measures";
import { Opinion } from "../overview/Opinion";
import { Themes, Tone } from "../overview/Themes";
import { ReportText } from "../overview/Report";
import type { RunStore } from "../run-store";
import { kindName, type Widget, type WidgetKind } from "./layout";
import { asOf, reasonFor } from "./readings";

/** How each number is measured, in the words of `docs/metrics.md`. */
const measures: Record<WidgetKind, string> = {
  support:
    "The share of people whose view of the statement is above +0.2 on a scale from \u22121, strongly oppose, to +1, strongly support. Everyone is asked alone, before the discussion and after it. The interval reflects the number of people only.",
  sentiment:
    "The mean of how people feel about the scenario, from \u22121 to +1. It can differ from whether they accept it. Up to \u22120.6 reads as very negative, up to \u22120.2 as negative, under 0.2 as mixed, under 0.6 as positive, and above that as very positive. One person counts as positive from +0.2 and as negative from \u22120.2.",
  agreement:
    "Agreement is 1 minus the standard deviation of people\u2019s views, which run from \u22121 to +1. Polarization grows when many people support the statement, many oppose it and they stand far apart, so it tells two camps from many people in the middle.",
  changed:
    "The people whose view in the final poll is another one than in their first answers, out of those who gave both. Answer noise is how many gave another view when they were asked twice with no discussion in between.",
  opinion:
    "The shares of support, neutral and oppose after each round. A person who was not active in a round keeps their last view.",
  decisions:
    "The answers to the outcomes you defined, from the final poll. For a choice, the share of people who picked each option. For a scale, the mean, the median and every answer. Open answers are grouped by what they say.",
  themes:
    "The share of a theme is the number of different people who wrote about it, out of everyone who wrote anything. Its lean is the mean view of those people. The model names the themes. The counts are made from the posts.",
  tone: "The share of people who reported each emotion as their main one.",
  segments: "The size, support and sentiment of each group of people.",
  voices:
    "Each response a person received is weighted: a reply counts 2, an agreement 1 and a disagreement a half. The share is that sum out of the same sum for everyone. It measures attention, not persuasion.",
  posts: 
    "First the posts with the most replies, the most agreement and the most disagreement, then those with the most responses, where a reply counts 2, an agreement 1 and a disagreement a half. Each post is listed once. What people answered to their own posts does not count.",
  activity: "Posts, replies and reactions in each round. Participation is how many of the people active in a round did any of these.",
  trust:
    "Every check looks at how the run went: who answered, how steady the answers were and whether the model did what it was asked. None of them can tell whether real people would answer the same.",
  report: "The model writes the report from the numbers and posts of this simulation. It does not change any number.",
  run: "Calls and tokens as the endpoint reported them. The estimate is made from the setup before a run.",
};

function Content(props: {
  widget: Widget;
  simulation: Simulation;
  results: Results;
  run: RunStore;
  onShowPosts: (themeId: string) => void;
  onShowPerson: (agentId: string) => void;
}) {
  const running = () => props.simulation.status === "running";
  const missing = () => reasonFor(props.widget.kind, props.simulation, props.results);
  const { kind } = props.widget;
  const content: Record<WidgetKind, () => JSX.Element> = {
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
      <If when={props.results.report !== null} else={<Absent>{missing()}</Absent>}>
        <ReportText report={props.results.report!} sample={props.simulation.sample} />
      </If>
    ),
    run: () => <RunDetails simulation={props.simulation} plannedCalls={props.run.plannedCalls()} />,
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
            <If
              when={props.results !== null || widget().kind === "run"}
              else={<Absent>{reasonFor(widget().kind, props.simulation, null)}</Absent>}
            >
              <Content
                widget={widget()}
                simulation={props.simulation}
                results={props.results!}
                run={props.run}
                onShowPosts={props.onShowPosts}
                onShowPerson={props.onShowPerson}
              />
            </If>
            <View class="gap-1">
              <Text role="header" class={`${captionText} font-semibold text-muted-foreground`}>How this is measured</Text>
              <Text class="select-text text-sm leading-5 text-muted-foreground">{measures[widget().kind]}</Text>
            </View>
          </View>
        )}
      </If>
    </Dialog>
  );
}
