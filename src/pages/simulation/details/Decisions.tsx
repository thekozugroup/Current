import { Text, View } from "nsh";
import type { Decision, Results } from "../../../api/types";
import { isEmpty, known, nobodyAnswered, scaleRange, shareAndCount, shareText } from "../../../viz/format";
import { changeText, exact, plain, signed } from "../../../ui";
import { Histogram } from "../../../viz/Histogram";
import { Bar, ChangeMark } from "../../../viz/marks";
import { doubtAbout } from "../words/checks";
import { ofKind, type Scale } from "../words/decisions";
import { Absent, Entry, QuoteText, Detail } from "./Detail";
import { Doubt, ResponseCounts, topOfEveryone } from "./Responses";

type Choice = Extract<Decision, { kind: "choice" }>;
type Open = Extract<Decision, { kind: "open" }>;

const quotesPerGroup = 2;

/** Why an outcome has no final result. */
const pending = (running: boolean, decision: Decision): string => {
  const { responses, baselineResponses } = decision;
  if (running) return "Appears when the run finishes.";
  if (responses === null && baselineResponses?.clear === 0) return "Nobody gave a clear answer, and there was no final poll.";
  if (responses && responses.asked > 0) return `${nobodyAnswered}, so there is no final result.`;
  return "No final result: nobody answered this in a final poll.";
};

function ChoiceResult(props: { decision: Choice; running: boolean }) {
  const final = () => props.decision.options.some((option) => option.latest !== null);
  const options = () =>
    props.decision.options
      .map((option) => ({ ...option, shown: option.latest ?? option.baseline }))
      .sort((a, b) => b.shown.share - a.shown.share);
  const answered = () => options().some(({ shown }) => !isEmpty(shown));
  return (
    <If when={answered()} else={<Absent>{pending(props.running, props.decision)}</Absent>}>
      <View class="gap-2.5">
        <If when={!final()}>
          <Absent>{`${pending(props.running, props.decision)} These are the first answers.`}</Absent>
        </If>
        <Each of={options()} key={(option) => option.option}>
          {(option) => (
            <View class="flex-row items-center gap-3">
              <Text class="w-[34%] text-sm text-foreground">{option().option}</Text>
              <Bar share={option().shown.share} />
              <Text class="w-[88px] text-sm tabular-nums text-foreground">{shareAndCount(option().shown)}</Text>
              <If when={known(option().change)}>
                {(change) => (
                  <View class="w-[84px] flex-row items-center gap-1.5">
                    <ChangeMark change={change().value} />
                    <Text class="text-xs tabular-nums text-subtle-foreground">{changeText(change().value)}</Text>
                  </View>
                )}
              </If>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}

const scaleChange = (change: number, decimals: number): string =>
  change === 0 ? "No change since the first answers" : `${signed(change, decimals)} since the first answers`;

function ScaleResult(props: { decision: Scale; running: boolean }) {
  const end = (value: number, label: string | null) => (label ? `${plain(value)}, ${label.toLowerCase()}` : plain(value));
  const missing = () => {
    const { baselineMean } = props.decision;
    const first = baselineMean === null ? "" : ` The mean of the first answers was ${exact(baselineMean)} ${scaleRange(props.decision)}.`;
    return `${pending(props.running, props.decision)}${first}`;
  };
  return (
    <If when={known(props.decision.mean)} else={<Absent>{missing()}</Absent>}>
      {(mean) => (
        <View class="flex-row flex-wrap items-start gap-x-8 gap-y-3">
          <View class="w-[132px] gap-0.5">
            <Text class="text-2xl font-semibold tabular-nums text-foreground">
              {exact(mean().value)}
              <Text class="text-sm font-normal text-muted-foreground">{` ${scaleRange(props.decision)}`}</Text>
            </Text>
            <Text class="text-xs tabular-nums text-subtle-foreground">
              {`Mean of ${props.decision.answered} answers`}
            </Text>
            <If when={known(props.decision.median)}>
              {(median) => <Text class="text-xs tabular-nums text-subtle-foreground">{`Median ${exact(median().value)}`}</Text>}
            </If>
            <If when={known(props.decision.change)}>
              {(change) => <Text class="text-xs tabular-nums text-subtle-foreground">{scaleChange(change().value, props.decision.decimals)}</Text>}
            </If>
          </View>
          <View class="min-w-[240px] flex-1">
            <Histogram
              bins={props.decision.distribution}
              minLabel={end(props.decision.min, props.decision.minLabel)}
              maxLabel={end(props.decision.max, props.decision.maxLabel)}
            />
          </View>
        </View>
      )}
    </If>
  );
}

function OpenResult(props: { decision: Open; running: boolean }) {
  const loose = () => props.decision.ungrouped.slice(0, quotesPerGroup);
  return (
    <If when={props.decision.answered > 0} else={<Absent>{pending(props.running, props.decision)}</Absent>}>
      <View class="gap-5">
        <Each of={props.decision.groups} key={(group) => group.label}>
          {(group) => (
            <View class="gap-2">
              <View class="flex-row items-baseline justify-between gap-4">
                <Text class="shrink text-sm font-medium text-foreground">{group().label}</Text>
                <Text class="shrink-0 text-sm tabular-nums text-muted-foreground">{shareText(group().share)}</Text>
              </View>
              <Each of={group().quotes.slice(0, quotesPerGroup)}>{(quote) => <QuoteText quote={quote()} />}</Each>
            </View>
          )}
        </Each>
        <If when={props.decision.ungrouped.length > 0}>
          <View class="gap-2">
            <View class="flex-row items-baseline justify-between gap-4">
              <Text class="shrink text-sm font-medium text-foreground">
                {props.decision.groups.length > 0 ? "Other answers" : "Answers"}
              </Text>
              <Text class="shrink-0 text-sm tabular-nums text-muted-foreground">
                {String(props.decision.ungrouped.length)}
              </Text>
            </View>
            <Each of={loose()}>{(quote) => <QuoteText quote={quote()} />}</Each>
          </View>
        </If>
      </View>
    </If>
  );
}

/** What came of the outcomes the person defined. */
export function Decisions(props: { results: Results; running: boolean; outcome: number | null }) {
  const shown = () => props.results.decisions.filter((_, index) => props.outcome === null || index === props.outcome);
  return (
    <If
      when={shown().length > 0}
      else={<Absent>No outcomes were defined. To add some, duplicate this simulation.</Absent>}
    >
      <Detail>
        <View class="-mb-5">
          <Each of={shown()} key={(decision) => decision.outcomeId}>
            {(decision, index) => (
              <Entry title={decision().prompt} first={index() === 0}>
                <If when={ofKind(decision(), "choice")}>
                  {(choice) => <ChoiceResult decision={choice()} running={props.running} />}
                </If>
                <If when={ofKind(decision(), "scale")}>
                  {(scale) => <ScaleResult decision={scale()} running={props.running} />}
                </If>
                <If when={ofKind(decision(), "open")}>
                  {(open) => <OpenResult decision={open()} running={props.running} />}
                </If>
                <Doubt warning={doubtAbout(props.results, decision().outcomeId)} ofEveryone={topOfEveryone(decision())} />
                <ResponseCounts last={decision().responses} first={decision().baselineResponses} source={props.results.finalSource} as="one of the options or a number on the scale" />
              </Entry>
            )}
          </Each>
        </View>
      </Detail>
    </If>
  );
}
