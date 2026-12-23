import { computed, effect, signal, Text, View, type JSX } from "nsh";
import { type ApiError, request } from "../../api/client";
import type { Comparison, ComparisonCaveat, DecisionDelta, FactorDifference, Responses, ResponsesPair, ShareDelta, SimulationSummary } from "../../api/types";
import { createNewest } from "../../state/answers";
import { captionText, Select, changeText, signedPoints } from "../../ui";
import { inList, leftOutOf, leftOutText, shareText } from "../../viz/format";
import { Cell, DataTable, HeadCell, TableLine } from "../../viz/DataTable";
import { Caution, hasLeftOut } from "../../viz/LeftOut";

const factorLine = ({ name, a, b }: FactorDifference): string => `${name}: ${a ?? "not set"} → ${b ?? "not set"}`;
/** Two shares can only be told apart when somebody is behind both. */
const comparable = ({ delta, low, high }: ShareDelta): { delta: number; low: number; high: number } | null =>
  delta === null || low === null || high === null ? null : { delta, low, high };
const interval = ({ low, high }: { low: number; high: number }): string => `interval ${signedPoints(low)} to ${signedPoints(high)}`;
const noDifference = "No clear answers to compare";
const sidesOf = ({ a, b }: ResponsesPair): Responses[] => [a, b].filter(hasLeftOut);
/**
 * Whether chance could have made the difference, and what else speaks against taking it as it is. The interval only
 * knows the clear answers, which is said when some are missing.
 */
export function verdict({ clear }: Pick<ShareDelta, "clear">, responses: ResponsesPair, caveat: ComparisonCaveat | null): string {
  if (caveat === "missingAnswers") return caveats.missingAnswers;
  const found = clear ? "Larger than chance alone would usually give" : "The difference could be chance";
  const counting = sidesOf(responses).length > 0 ? `${found}, counting clear answers only` : found;
  return caveat === null ? counting : `${counting}. ${caveats[caveat]}`;
}
/** Why a difference cannot be taken as it is. */
const caveats: Record<ComparisonCaveat, string> = {
  missingAnswers: "Too many answers are missing to call this a clear difference",
  partialRun: "At least one of the runs did not finish",
};
/** Whether a run's result should not be used, so that no difference says anything. The engine's note opens with it. */
const isUnusable = ({ unusable }: Comparison): boolean => unusable.a || unusable.b;
/**
 * Whether the engine's note says more than the line under the difference. With one thing changed between two whole
 * runs that everyone answered, it does not.
 */
export function needsNote(comparison: Comparison): boolean {
  const { factors, otherDifferences, caveat, supportResponses, decisions } = comparison;
  const missing = [supportResponses, ...decisions.map(({ responses }) => responses)].some((pair) => sidesOf(pair).length > 0);
  return factors.length !== 1 || otherDifferences.length > 0 || caveat !== null || isUnusable(comparison) || missing;
}
/** An option's share on one side: "54% · 13 of 24". */
const sideText = (share: ShareDelta["a"]): string => shareText(share, "None clear");
/** How far the second share is from the first, with what chance could make of it. */
function differenceText(change: ShareDelta): string {
  const found = comparable(change);
  return found ? `${changeText(found.delta)}, ${interval(found)}` : noDifference;
}

/** The newest finished simulation comes last, as the one a change led to. */
export function latestPair(completed: readonly SimulationSummary[]): [string, string] | null {
  const byDate = [...completed].sort((a, b) => (b.finishedAt ?? "").localeCompare(a.finishedAt ?? ""));
  return byDate.length < 2 ? null : [byDate[1].id, byDate[0].id];
}

/** One thing about the comparison, beside its name. */
function Fact(props: { title: string; children: JSX.Element }) {
  return (
    <View class="flex-row gap-4">
      <Text class={`${captionText} w-28 shrink-0 text-muted-foreground`}>{props.title}</Text>
      <View class="min-w-0 flex-1 gap-1">{props.children}</View>
    </View>
  );
}

function Line(props: { children: JSX.Element }) {
  return <Text class="select-text text-sm leading-5 text-foreground">{props.children}</Text>;
}

/** Who is missing on each side, or that a run has no such counts. A caution where they could change a side. */
function LeftOutSides(props: { responses: ResponsesPair; from: string; to: string }) {
  const text = () => {
    const { a, b } = props.responses;
    const side = (responses: Responses | null, name: string) =>
      hasLeftOut(responses) ? [`${leftOutOf(responses)} in \u201c${name}\u201d (${leftOutText(responses)})`] : [];
    const missing = [...side(a, props.from), ...side(b, props.to)];
    const uncounted = [...(a === null ? [props.from] : []), ...(b === null ? [props.to] : [])].map((name) => `\u201c${name}\u201d`);
    return [
      missing.length > 0 ? `${missing.join(", ")}.` : "",
      uncounted.length > 0 ? `Missing answers were not recorded in ${inList(uncounted)}.` : "",
    ].filter(Boolean).join(" ");
  };
  return (
    <If when={text() !== ""}>
      <If
        when={sidesOf(props.responses).some(({ inDoubt }) => inDoubt)}
        else={<Text class={`${captionText} tabular-nums text-muted-foreground`}>{text()}</Text>}
      >
        <Caution lines={4}>{text()}</Caution>
      </If>
    </If>
  );
}

/** The difference in support, and whether it is more than chance. */
function SupportDifference(props: { comparison: Comparison; from: string; to: string }) {
  const support = () => props.comparison.support;
  const both = () => comparable(support());
  const headline = () => {
    const found = both();
    return found ? changeText(found.delta) : noDifference;
  };
  const sides = () => {
    const found = both();
    return `${shareText(support().a)} in \u201c${props.from}\u201d, ${shareText(support().b)} in \u201c${props.to}\u201d${found ? `, 95% ${interval(found)}` : ""}`;
  };
  return (
    <View class="gap-1">
      <Text class={`${captionText} text-muted-foreground`}>Difference in support</Text>
      <Text class="text-2xl font-semibold tabular-nums text-foreground">{headline()}</Text>
      <If when={both() && !isUnusable(props.comparison)}>
        <Text class="text-sm font-medium text-foreground">{verdict(support(), props.comparison.supportResponses, props.comparison.caveat)}</Text>
      </If>
      <Text class="text-sm tabular-nums leading-5 text-muted-foreground">{sides()}</Text>
      <LeftOutSides responses={props.comparison.supportResponses} from={props.from} to={props.to} />
    </View>
  );
}

/** One question of both simulations, with the shares of its options. */
function DecisionDifference(props: { decision: DecisionDelta; from: string; to: string }) {
  return (
    <View class="gap-1">
      <Text class="text-sm font-semibold text-foreground">{props.decision.prompt}</Text>
      <If when={props.decision.caveat}>
        {(caveat) => <Text class="text-sm font-medium text-foreground">{caveats[caveat()]}</Text>}
      </If>
      <LeftOutSides responses={props.decision.responses} from={props.from} to={props.to} />
      <DataTable label={props.decision.prompt}>
        <TableLine head>
          <HeadCell class="flex-1">Option</HeadCell>
          <HeadCell class="w-[104px]">From</HeadCell>
          <HeadCell class="w-[104px]">To</HeadCell>
          <HeadCell class="w-[196px]">Difference</HeadCell>
        </TableLine>
        <Each of={props.decision.options} key={(option) => option.option}>
          {(option) => (
            <TableLine>
              <Cell class="min-w-0 flex-1">{option().option}</Cell>
              <Cell class="w-[104px]">{sideText(option().change.a)}</Cell>
              <Cell class="w-[104px]">{sideText(option().change.b)}</Cell>
              <Cell class="w-[196px]" muted={!option().change.clear}>{differenceText(option().change)}</Cell>
            </TableLine>
          )}
        </Each>
      </DataTable>
    </View>
  );
}

/** What came of comparing the simulations named `from` and `to`. */
function Found(props: { comparison: Comparison; from: string; to: string }) {
  return (
    <View class="max-w-[760px] gap-5" testID="comparison">
      <SupportDifference comparison={props.comparison} from={props.from} to={props.to} />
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
        <If when={needsNote(props.comparison)}>
          <Fact title="How to read it">
            <Line>{props.comparison.note}</Line>
          </Fact>
        </If>
      </View>
      <Each of={props.comparison.decisions} key={(decision) => decision.prompt}>
        {(decision) => <DecisionDifference decision={decision()} from={props.from} to={props.to} />}
      </Each>
    </View>
  );
}

/** Two simulations side by side: what was changed, and whether the difference is more than chance. */
export function Compare(props: { completed: SimulationSummary[] }) {
  const first = signal<string | null>(null);
  const second = signal<string | null>(null);
  const comparison = signal<Comparison | null>(null);
  const error = signal<ApiError | null>(null);
  const known = (id: string) => props.completed.some((simulation) => simulation.id === id);
  // Two values, not a pair: the lists are read again all the time during a run, and only another choice asks
  // for another comparison.
  const chosen = (own: string | null, newest: string) => (own !== null && known(own) ? own : newest);
  const from = computed(() => chosen(first(), latestPair(props.completed)?.[0] ?? ""));
  const to = computed(() => chosen(second(), latestPair(props.completed)?.[1] ?? ""));
  const options = (other: string) =>
    props.completed.map(({ id, name }) => ({ value: id, label: name, disabled: id === other }));
  const nameOf = (id: string) => props.completed.find((simulation) => simulation.id === id)?.name ?? "";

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
  return (
    <View class="gap-5">
      <Text role="header" class="text-base font-semibold text-foreground">
        Compare
      </Text>
      <View class="max-w-[760px] flex-row gap-4">
        <View class="flex-1">
          <Select
            label="From"
            testID="compare-a"
            options={options(to())}
            value={from()}
            onChange={(id) => first.set(id)}
            placeholder="Choose a simulation"
          />
        </View>
        <View class="flex-1">
          <Select
            label="To"
            testID="compare-b"
            options={options(from())}
            value={to()}
            onChange={(id) => second.set(id)}
            placeholder="Choose a simulation"
          />
        </View>
      </View>
      <If when={error()}>
        {(failure) => <Text class="text-sm leading-5 text-muted-foreground">{failure().message}</Text>}
      </If>
      <If when={comparison()}>
        {(found) => <Found comparison={found()} from={nameOf(found().a)} to={nameOf(found().b)} />}
      </If>
    </View>
  );
}
