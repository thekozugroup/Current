import { cleanup, computed, effect, signal, Text, View, type JSX } from "nsh";
import { type ApiError, normalizeError, request } from "../../api/client";
import type { Comparison, ComparisonCaveat, FactorDifference, Responses, ResponsesPair, ShareDelta, SimulationSummary } from "../../api/types";
import { captionText, Select, changeText, percent, signedPoints } from "../../ui";
import { inList, isEmpty, leftOutOf, leftOutText, ofTotal, shareText } from "../../viz/format";
import { Cell, DataTable, HeadCell, TableLine } from "../../viz/DataTable";
import { Caution, hasLeftOut } from "../../viz/LeftOut";

const factorLine = ({ name, a, b }: FactorDifference): string => `${name}: ${a ?? "not set"} \u2192 ${b ?? "not set"}`;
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
/**
 * Whether the engine's note says more than the line under the difference. With one thing changed between two whole
 * runs that everyone answered, it does not.
 */
export function needsNote({ factors, otherDifferences, caveat, supportResponses, decisions }: Comparison): boolean {
  const missing = [supportResponses, ...decisions.map(({ responses }) => responses)].some((pair) => sidesOf(pair).length > 0);
  return factors.length !== 1 || otherDifferences.length > 0 || caveat !== null || missing;
}
/** An option's share on one side: "54% \u00b7 13 of 24". */
const sideText = (share: ShareDelta["a"]): string => (isEmpty(share) ? "None clear" : `${percent(share.share)} \u00b7 ${ofTotal(share)}`);

/** The newest finished simulation comes last, as the one a change led to. */
export function latestPair(completed: readonly SimulationSummary[]): [string, string] | null {
  const byDate = [...completed].sort((a, b) => (b.finishedAt ?? "").localeCompare(a.finishedAt ?? ""));
  return byDate.length < 2 ? null : [byDate[1].id, byDate[0].id];
}

function Part(props: { title: string; children: JSX.Element }) {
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

/** Two simulations side by side: what was changed, and whether the difference is more than chance. */
export function Compare(props: { completed: SimulationSummary[] }) {
  const first = signal<string | null>(null);
  const second = signal<string | null>(null);
  const comparison = signal<Comparison | null>(null);
  const error = signal<ApiError | null>(null);
  const known = (id: string | null) => props.completed.some((simulation) => simulation.id === id);
  // Two values, not a pair: the lists are read again all the time during a run, and only another choice asks
  // for another comparison.
  const from = computed(() => (known(first()) ? first()! : latestPair(props.completed)![0]));
  const to = computed(() => (known(second()) ? second()! : latestPair(props.completed)![1]));
  const options = (other: string) =>
    props.completed.map(({ id, name }) => ({ value: id, label: name, disabled: id === other }));
  const nameOf = (id: string) => props.completed.find((simulation) => simulation.id === id)?.name ?? "";

  let current = 0;
  effect(() => {
    const [a, b] = [from(), to()];
    const number = ++current;
    if (a === b) return;
    void request("simulations/compare", { a, b }).then(
      (answer) => {
        if (number !== current) return;
        comparison.set(answer);
        error.set(null);
      },
      (reason: unknown) => {
        if (number !== current) return;
        comparison.set(null);
        error.set(normalizeError(reason));
      },
    );
  });
  cleanup(() => current++);
  const support = () => comparison()!.support;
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
      <If when={error() !== null}>
        <Text class="text-sm leading-5 text-muted-foreground">{error()!.message}</Text>
      </If>
      <If when={comparison() !== null}>
        <View class="max-w-[760px] gap-5" testID="comparison">
          <View class="gap-1">
            <Text class={`${captionText} text-muted-foreground`}>Difference in support</Text>
            <Text class="text-2xl font-semibold tabular-nums text-foreground">{comparable(support()) ? changeText(comparable(support())!.delta) : noDifference}</Text>
            <If when={comparable(support()) !== null}>
              <Text class="text-sm font-medium text-foreground">{verdict(support(), comparison()!.supportResponses, comparison()!.caveat)}</Text>
            </If>
            <Text class="text-sm tabular-nums leading-5 text-muted-foreground">
              {`${shareText(support().a)} in \u201c${nameOf(comparison()!.a)}\u201d, ${shareText(support().b)} in \u201c${nameOf(comparison()!.b)}\u201d${comparable(support()) ? `, 95% ${interval(comparable(support())!)}` : ""}`}
            </Text>
            <LeftOutSides responses={comparison()!.supportResponses} from={nameOf(comparison()!.a)} to={nameOf(comparison()!.b)} />
          </View>
          <View class="gap-3">
            <Part title="Changed factors">
              <If when={comparison()!.factors.length > 0} else={<Line>None</Line>}>
                <Each of={comparison()!.factors} key={(factor) => factor.name}>
                  {(factor) => <Line>{factorLine(factor())}</Line>}
                </Each>
              </If>
            </Part>
            <If when={comparison()!.otherDifferences.length > 0}>
              <Part title="Also different">
                <Line>{comparison()!.otherDifferences.join(", ")}</Line>
              </Part>
            </If>
            <If when={needsNote(comparison()!)}>
              <Part title="How to read it">
                <Line>{comparison()!.note}</Line>
              </Part>
            </If>
          </View>
          <Each of={comparison()!.decisions} key={(decision) => decision.prompt}>
            {(decision) => (
              <View class="gap-1">
                <Text class="text-sm font-semibold text-foreground">{decision().prompt}</Text>
                <If when={decision().caveat !== null}>
                  <Text class="text-sm font-medium text-foreground">{caveats[decision().caveat!]}</Text>
                </If>
                <LeftOutSides responses={decision().responses} from={nameOf(comparison()!.a)} to={nameOf(comparison()!.b)} />
                <DataTable label={decision().prompt}>
                  <TableLine head>
                    <HeadCell class="flex-1">Option</HeadCell>
                    <HeadCell class="w-[104px]">From</HeadCell>
                    <HeadCell class="w-[104px]">To</HeadCell>
                    <HeadCell class="w-[196px]">Difference</HeadCell>
                  </TableLine>
                  <Each of={decision().options} key={(option) => option.option}>
                    {(option) => (
                      <TableLine>
                        <Cell class="min-w-0 flex-1">{option().option}</Cell>
                        <Cell class="w-[104px]">{sideText(option().change.a)}</Cell>
                        <Cell class="w-[104px]">{sideText(option().change.b)}</Cell>
                        <Cell class="w-[196px]" muted={!option().change.clear}>
                          {comparable(option().change) ? `${changeText(option().change.delta!)}, ${interval(comparable(option().change)!)}` : noDifference}
                        </Cell>
                      </TableLine>
                    )}
                  </Each>
                </DataTable>
              </View>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}
