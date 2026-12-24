import { cleanup, computed, effect, signal, Text, View, type JSX, type ViewRef } from "nsh";
import { type ApiError, request } from "../../api/client";
import type { Comparison, ComparisonCaveat, DecisionDelta, ResponsesPair, ScaleDelta, SimulationSummary } from "../../api/types";
import { createNewest } from "../../state/answers";
import { askFor } from "../../state/arrival";
import { openSimulation } from "../../state/router";
import { Button, captionText, grown, plain, Select } from "../../ui";
import { shareText } from "../../viz/format";
import { Cell, DataTable, HeadCell, TableLine, WideCell } from "../../viz/DataTable";
import { shortName } from "../../viz/graph-geometry";
import { Caution } from "../../viz/LeftOut";
import { choosePair, isAsked, pairIn, setSeen } from "./comparing";
import {
  caveats,
  type Difference,
  differenceNote,
  factorLine,
  isInDoubt,
  leftOutReason,
  meanText,
  missingText,
  type Names,
  noDifference,
  readingNote,
  scaleDifference,
  shareDifference,
  sideText,
  unusableText,
  verdict,
} from "./comparison-words";

/** What another choice of simulations changes, read out once it is there. */
function ReadOut(props: { testID?: string; children: JSX.Element }) {
  return <View role="status" accessibilityLiveRegion="polite" testID={props.testID} class="gap-1">{props.children}</View>;
}

/** One thing about the comparison, beside its name. */
function Fact(props: { title: string; children: JSX.Element }) {
  return (
    <View class="flex-row gap-4">
      <Text class={`${captionText} shrink-0 pt-0.5 text-muted-foreground`} style={{ width: grown(112) }}>{props.title}</Text>
      <View class="min-w-0 flex-1 gap-1">{props.children}</View>
    </View>
  );
}

function Line(props: { children: JSX.Element }) {
  return <Text class="select-text text-sm leading-5 text-foreground">{props.children}</Text>;
}

function QuestionTitle(props: { children: string }) {
  return <Text role="header" class="text-sm font-semibold text-foreground">{props.children}</Text>;
}

/** Who is missing on each side. A caution where they could change a side. */
function LeftOutSides(props: { responses: ResponsesPair; names: Names }) {
  const text = () => missingText(props.responses, props.names);
  return (
    <If when={text() !== ""}>
      <If
        when={isInDoubt(props.responses)}
        else={<Text class={`${captionText} tabular-nums text-muted-foreground`}>{text()}</Text>}
      >
        <Caution lines={4}>{text()}</Caution>
      </If>
    </If>
  );
}

/** The difference in support, and whether it is more than chance. */
function SupportDifference(props: { comparison: Comparison; names: Names }) {
  const support = () => props.comparison.support;
  const found = () => shareDifference(support());
  const sides = () => {
    const both = `${shareText(support().a)} in “${props.names.from}”, ${shareText(support().b)} in “${props.names.to}”`;
    const interval = found()?.interval;
    return interval ? `${both}, 95% interval ${interval}` : both;
  };
  return (
    <View class="gap-1">
      <ReadOut testID="support-difference">
        <Text class={`${captionText} text-muted-foreground`}>Difference in support</Text>
        <Text class="text-2xl font-semibold tabular-nums text-foreground">{found()?.change ?? noDifference}</Text>
        <If when={found()}>
          {(difference) => (
            <Text class="text-sm font-medium text-foreground">
              {verdict(support(), difference(), props.comparison.supportResponses, props.comparison.caveat)}
            </Text>
          )}
        </If>
      </ReadOut>
      <Text class="text-sm tabular-nums leading-5 text-muted-foreground">{sides()}</Text>
      <LeftOutSides responses={props.comparison.supportResponses} names={props.names} />
    </View>
  );
}

/** An answer to a question, or the mean of all, on each side. */
interface DifferenceRow {
  name: string;
  from: string;
  to: string;
  difference: Difference | null;
}

const optionRows = ({ options }: DecisionDelta): DifferenceRow[] =>
  options.map(({ option, change }) => ({ name: option, from: sideText(change.a), to: sideText(change.b), difference: shareDifference(change) }));

const meanRow = (scale: ScaleDelta): DifferenceRow => ({
  name: `Mean, from ${plain(scale.min)} to ${plain(scale.max)}`,
  from: meanText(scale.a, scale.responses.a, scale.decimals),
  to: meanText(scale.b, scale.responses.b, scale.decimals),
  difference: scaleDifference(scale),
});

/** How wide the columns beside the answers are. */
const SIDE = 112;
const DIFFERENCE = 200;

/** One question of both simulations, side by side. */
function QuestionDifference(props: {
  question: DecisionDelta | ScaleDelta;
  /** What the rows are. */
  rowName: "Option" | "Scale";
  rows: DifferenceRow[];
  names: Names;
}) {
  const caveat = (): ComparisonCaveat | null => props.question.caveat;
  return (
    <View class="gap-1">
      <QuestionTitle>{props.question.prompt}</QuestionTitle>
      <If when={caveat()}>
        {(reason) => <Text class="text-sm font-medium text-foreground">{caveats[reason()]}</Text>}
      </If>
      <LeftOutSides responses={props.question.responses} names={props.names} />
      <DataTable label={props.question.prompt}>
        <TableLine head>
          <HeadCell class="flex-1">{props.rowName}</HeadCell>
          <HeadCell width={SIDE}>From</HeadCell>
          <HeadCell width={SIDE}>To</HeadCell>
          <HeadCell width={DIFFERENCE}>Difference, 95% interval</HeadCell>
        </TableLine>
        <Each of={props.rows} key={(row) => row.name}>
          {(row) => (
            <TableLine>
              <Cell class="min-w-0 flex-1">{row().name}</Cell>
              <Cell width={SIDE}>{row().from}</Cell>
              <Cell width={SIDE}>{row().to}</Cell>
              <WideCell width={DIFFERENCE}>
                <If when={row().difference} else={<Text class="flex-1 text-sm text-subtle-foreground">{noDifference}</Text>}>
                  {(found) => (
                    <View class="min-w-0 flex-1">
                      <Text class={`text-sm tabular-nums ${found().clear ? "font-semibold text-foreground" : "text-muted-foreground"}`}>
                        {found().change}
                      </Text>
                      <Text class={`${captionText} tabular-nums text-muted-foreground`}>{differenceNote(found(), caveat())}</Text>
                    </View>
                  )}
                </If>
              </WideCell>
            </TableLine>
          )}
        </Each>
      </DataTable>
    </View>
  );
}

/** Leads to the page of a simulation, where all of its answers are. */
function OpenLink(props: { id: string; name: string }) {
  return (
    <Button
      label={`Open “${shortName(props.name)}”`}
      spokenLabel={`Open “${props.name}”`}
      look="quiet"
      flush="start"
      onPress={() => {
        askFor("page", props.id);
        openSimulation(props.id);
      }}
    />
  );
}

/** What was changed between the two, and how that limits what a difference says. */
function Setup(props: { comparison: Comparison; note: string | null }) {
  return (
    <View class="gap-3">
      <Fact title="Changed factors">
        <If when={props.comparison.factors.length > 0} else={<Line>None</Line>}>
          <Each of={props.comparison.factors} key={(factor) => factor.name}>
            {(factor) => <Line>{factorLine(factor())}</Line>}
          </Each>
        </If>
      </Fact>
      <If when={props.comparison.otherDifferences.length > 0}>
        <Fact title="Also different">
          <Line>{props.comparison.otherDifferences.join(", ")}</Line>
        </Fact>
      </If>
      <If when={props.note}>
        {(note) => (
          <Fact title="How to read it">
            <Line>{note()}</Line>
          </Fact>
        )}
      </If>
    </View>
  );
}

/** The questions that are not compared, why, and the way to their answers. */
function LeftOutQuestions(props: { comparison: Comparison; names: Names }) {
  return (
    <View class="gap-2.5" testID="not-compared">
      <QuestionTitle>Not compared</QuestionTitle>
      <Each of={props.comparison.notCompared} key={({ reason, prompt }) => `${reason}/${prompt}`}>
        {(question) => (
          <View>
            <Line>{question().prompt}</Line>
            <Text class={`${captionText} text-muted-foreground`}>{leftOutReason(question(), props.names)}</Text>
          </View>
        )}
      </Each>
      <View class="flex-row flex-wrap gap-x-8">
        <OpenLink id={props.comparison.a} name={props.names.from} />
        <OpenLink id={props.comparison.b} name={props.names.to} />
      </View>
    </View>
  );
}

/** That the comparison must not be used, with the way to why, and no numbers. */
function Unusable(props: { comparison: Comparison; names: Names; warning: string }) {
  return (
    <>
      <View class="gap-1" testID="comparison-unusable">
        <ReadOut><Caution lines={4}>{props.warning}</Caution></ReadOut>
        <View class="flex-row flex-wrap gap-x-8">
          <If when={props.comparison.unusable.a}>
            <OpenLink id={props.comparison.a} name={props.names.from} />
          </If>
          <If when={props.comparison.unusable.b}>
            <OpenLink id={props.comparison.b} name={props.names.to} />
          </If>
        </View>
      </View>
      <Setup comparison={props.comparison} note={null} />
    </>
  );
}

/** What came of comparing the two simulations. */
function Found(props: { comparison: Comparison; names: Names }) {
  return (
    <View class="gap-6" testID="comparison">
      <If
        when={unusableText(props.comparison.unusable, props.names)}
        else={
          <>
            <SupportDifference comparison={props.comparison} names={props.names} />
            <Setup comparison={props.comparison} note={readingNote(props.comparison)} />
            <Each of={props.comparison.decisions} key={({ prompt }) => prompt}>
              {(decision) => (
                <QuestionDifference question={decision()} rowName="Option" rows={optionRows(decision())} names={props.names} />
              )}
            </Each>
            <Each of={props.comparison.scales} key={({ prompt }) => prompt}>
              {(scale) => <QuestionDifference question={scale()} rowName="Scale" rows={[meanRow(scale())]} names={props.names} />}
            </Each>
            <If when={props.comparison.notCompared.length > 0}>
              <LeftOutQuestions comparison={props.comparison} names={props.names} />
            </If>
          </>
        }
      >
        {(warning) => <Unusable comparison={props.comparison} names={props.names} warning={warning()} />}
      </If>
    </View>
  );
}

/** Two simulations side by side: what was changed, and whether the difference is more than chance. */
export function Compare(props: { spaceId: string; completed: SimulationSummary[] }) {
  const comparison = signal<Comparison | null>(null);
  const error = signal<ApiError | null>(null);
  // Two values, not a pair: the lists are read again all the time during a run, and only another choice asks
  // for another comparison.
  const from = computed(() => pairIn(props.spaceId, props.completed)?.from ?? "");
  const to = computed(() => pairIn(props.spaceId, props.completed)?.to ?? "");
  const options = (other: string) =>
    props.completed.map(({ id, name }) => ({ value: id, label: name, disabled: id === other }));
  const nameOf = (id: string) => props.completed.find((simulation) => simulation.id === id)?.name ?? "";
  /** After a step to another space the comparison of the last one is still here, whose simulations are not. */
  const shown = () => {
    const found = comparison();
    return found && nameOf(found.a) && nameOf(found.b) ? found : null;
  };

  const newest = createNewest();
  effect(() => {
    const [a, b] = [from(), to()];
    if (a === b) return newest.drop();
    void newest(
      () => request("simulations/compare", { a, b }),
      (answer) => {
        comparison.set(answer);
        error.set(null);
      },
      (failure) => {
        comparison.set(null);
        error.set(failure);
      },
    );
  });

  let section: ViewRef | undefined;
  let second: { focus: () => void } | undefined;
  // Who asked for the comparison finds it at the top of the page, with the focus on what they may want to change.
  effect(() => {
    if (!isAsked(props.spaceId) || (!shown() && !error())) return;
    // The page is laid out after this.
    const timer = setTimeout(() => {
      setSeen();
      // In this order: a field scrolls its page to itself as it gets the focus, from where the page last was drawn.
      second?.focus();
      section?.reveal({ vertical: "start", animated: false });
    }, 0);
    cleanup(() => clearTimeout(timer));
  });
  return (
    <View ref={(view: ViewRef) => (section = view)} testID="compare" class="-mt-4 gap-5 pt-4">
      <Text role="header" class="text-base font-semibold text-foreground">
        Compare
      </Text>
      <View class="flex-row gap-4">
        <View class="flex-1">
          <Select
            label="From"
            testID="compare-a"
            options={options(to())}
            value={from()}
            onChange={(id) => choosePair(props.spaceId, { from: id, to: to() })}
            placeholder="Choose a simulation"
          />
        </View>
        <View class="flex-1">
          <Select
            label="To"
            testID="compare-b"
            options={options(from())}
            value={to()}
            onChange={(id) => choosePair(props.spaceId, { from: from(), to: id })}
            placeholder="Choose a simulation"
            ref={(field) => (second = field)}
          />
        </View>
      </View>
      <If when={error()}>
        {(failure) => (
          <ReadOut testID="comparison-failed">
            <Text class="text-sm leading-5 text-muted-foreground">{failure().message}</Text>
          </ReadOut>
        )}
      </If>
      <If when={shown()}>
        {(found) => <Found comparison={found()} names={{ from: nameOf(found().a), to: nameOf(found().b) }} />}
      </If>
    </View>
  );
}
