import { computed, Text, View } from "nsh";
import type { Decision, Responses } from "../../../../api/types";
import { captionText, counted, plain, signed } from "../../../../ui";
import { Cut, safeWidth } from "../../../../viz/Cut";
import { known, scaleRange, shareAndCount } from "../../../../viz/format";
import { hasLeftOut, ifLeftOut, type LeftOutForm, LeftOutLine, leftOutWidth } from "../../../../viz/LeftOut";
import { planLists, planRows, type RowPlan } from "../../../../viz/share-rows";
import { answersOf, isFirstOnly, meanOf, noOutcomes, ofKind, readDecision, type Scale } from "../../words/decisions";
import { inShort, isMissing } from "../../words/reading";
import { CAPTION_LINE, type FaceProps, FigureFace, Foot, Nothing, ShareList, SplitFace, TEXT_LINE, textOf } from "../parts";

const asItems = (decision: Decision) =>
  answersOf(decision).map(({ name, share }) => ({ name, share: share.share, value: shareAndCount(share) }));

/** At most five options, and what is left of them as one more. */
function withOther(decision: Decision): { name: string; share: number; value: string }[] {
  const answers = answersOf(decision);
  if (answers.length <= 6) return asItems(decision);
  const other = answers.slice(5);
  const count = other.reduce((sum, { share }) => sum + share.count, 0);
  const share = other.reduce((sum, one) => sum + one.share.share, 0);
  return [...asItems(decision).slice(0, 5), { name: "Other", share, value: shareAndCount({ share, count }) }];
}

/** How many people gave each answer on a scale, without its numbers. */
function ScaleBars(props: { decision: Scale; height: number }) {
  const most = () => Math.max(1, ...props.decision.distribution.map((bin) => bin.count));
  return (
    <View
      role="image"
      accessibilityLabel={props.decision.distribution.filter((bin) => bin.count > 0).map((bin) => `${plain(bin.from)}: ${bin.count}`).join(", ")}
      class="gap-1"
    >
      <View class="flex-row items-end gap-0.5 border-b border-tick" style={{ height: props.height }}>
        <Each of={props.decision.distribution} key={(_, index) => index}>
          {(bin) => <View class="flex-1 rounded-t-(--radius-tick) bg-subtle-foreground" style={{ height: (bin().count / most()) * (props.height - 1) }} />}
        </Each>
      </View>
      <View class="flex-row justify-between gap-3">
        <Cut class={`${captionText} min-w-0 shrink tabular-nums text-muted-foreground`}>{plain(props.decision.min)}</Cut>
        <Cut class={`${captionText} min-w-0 shrink tabular-nums text-muted-foreground`}>{plain(props.decision.max)}</Cut>
      </View>
    </View>
  );
}

/** How much is said beside a question about who is missing: with a caution, only how many. */
const besideForm = ({ inDoubt }: Responses): LeftOutForm => (inDoubt ? "count" : "parts");

/** A question of the large widget, which says when only the first answers to it are shown. */
const promptOf = (decision: Decision): string => `${isFirstOnly(decision) ? "First answers: " : ""}${decision.prompt}`;

/** How many lines a question takes beside who is missing from it. */
function promptLines(decision: Decision, running: boolean, width: number): number {
  const reading = readDecision(decision, running);
  const beside = !isMissing(reading) && hasLeftOut(reading.responses) ? leftOutWidth(reading.responses, besideForm(reading.responses)) + PROMPT_SPACE : 0;
  return safeWidth(promptOf(decision), 12) > width - beside ? 2 : 1;
}

/** One outcome of the large widget: its question and what people answered. */
function DecisionPart(props: { decision: Decision; running: boolean; plan: RowPlan }) {
  const reading = () => readDecision(props.decision, props.running);
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : null;
  };
  const inOwnWords = () => `${ofKind(props.decision, "open")?.answered ?? 0} answers in people\u2019s own words`;
  return (
    <View style={{ gap: PROMPT_GAP }}>
      <View class="flex-row items-start" style={{ gap: PROMPT_SPACE }}>
        <Cut class={`min-w-0 flex-1 ${captionText} text-muted-foreground`} lines={2}>{promptOf(props.decision)}</Cut>
        <If when={missing() === null ? ifLeftOut(reading().responses) : null}>
          {(responses) => (
            <View style={{ width: leftOutWidth(responses(), besideForm(responses())) }}>
              <LeftOutLine responses={responses()} form={besideForm(responses())} />
            </View>
          )}
        </If>
      </View>
      <If
        when={missing()}
        else={
          <If
            when={ofKind(props.decision, "scale")}
            else={
              <If when={answersOf(props.decision).length > 0} else={<Text class="text-sm text-foreground">{inOwnWords()}</Text>}>
                <ShareList items={asItems(props.decision)} plan={props.plan} />
              </If>
            }
          >
            {(scale) => <ScaleLine decision={scale()} />}
          </If>
        }
      >
        {(reason) => <Text class="text-sm text-foreground">{reason()}</Text>}
      </If>
    </View>
  );
}

/** Where the mean lies between the ends of a scale. */
function ScaleLine(props: { decision: Scale }) {
  const at = (mean: number) => (mean - props.decision.min) / Math.max(1e-9, props.decision.max - props.decision.min);
  return (
    <If when={known(meanOf(props.decision))}>
      {(mean) => (
        <View class="h-4 flex-row items-center gap-2.5">
          <Cut class="min-w-0 flex-1 text-sm tabular-nums text-foreground">{`${plain(mean().value)} ${scaleRange(props.decision)} on average`}</Cut>
          <View accessibilityElementsHidden class="h-2 w-10 justify-center">
            <View class="h-px bg-track" />
            <View class="absolute top-0 size-2 rounded-full bg-foreground" style={{ left: `${at(mean().value) * 80}%` }} />
          </View>
          <If when={known(props.decision.change)}>
            {(change) => (
              <Text class={`${captionText} shrink-0 tabular-nums text-foreground`}>{`${signed(change().value, 1)} since ${inShort}`}</Text>
            )}
          </If>
        </View>
      )}
    </If>
  );
}

const SHOWN_OUTCOMES = 4;
const PART_GAP = 14;
const PROMPT_GAP = 6;
/** Between a question and who is missing from it. */
const PROMPT_SPACE = 12;
/** The lines under the lists, each with the space over it: how many outcomes are left, and who is missing from one. */
const REST_FOOT = CAPTION_LINE + 9;
const NOTE_LINE = CAPTION_LINE + 4;
/** The ends of a scale under its bars, with the space over them. */
const UNDER_BARS = CAPTION_LINE + 11;

/** How the answers of each outcome are laid out when together with their questions they have `height`. */
function plansFor(decisions: readonly Decision[], running: boolean, width: number, height: number): RowPlan[] {
  const prompts = decisions.reduce((sum, decision) => sum + promptLines(decision, running, width) * CAPTION_LINE + PROMPT_GAP, 0);
  const lists = decisions.map((decision) => (isMissing(readDecision(decision, running)) ? [] : asItems(decision).map(textOf)));
  // A scale, or a reason why there is nothing, is one line.
  const lines = lists.filter((items) => items.length === 0).length * TEXT_LINE;
  return planLists(lists, width, height - prompts - lines - PART_GAP * (decisions.length - 1));
}

function AllOutcomes(props: FaceProps) {
  const running = () => props.simulation.status === "running";
  const all = () => props.results.decisions;
  const shown = () => all().slice(0, SHOWN_OUTCOMES);
  const rest = () => all().length - shown().length;
  const plans = computed(() => plansFor(shown(), running(), props.room.width, props.room.height - (rest() > 0 ? REST_FOOT : 0)));
  return (
    <If when={all().length > 0} else={<Nothing>{noOutcomes}</Nothing>}>
      <View class="flex-1 justify-between">
        <View style={{ gap: PART_GAP }}>
          <Each of={shown()} key={(decision) => decision.outcomeId}>
            {(decision, index) => <DecisionPart decision={decision()} running={running()} plan={plans()[index()]} />}
          </Each>
        </View>
        <If when={rest() > 0}>
          <Foot>{`and ${counted(rest(), "more outcome", "more outcomes")}`}</Foot>
        </If>
      </View>
    </If>
  );
}

/** One outcome: a scale has its figure and bars, the others a list of the answers. */
function OneOutcome(props: FaceProps & { decision: Decision }) {
  const reading = () => readDecision(props.decision, props.simulation.status === "running");
  const items = () => withOther(props.decision);
  /** Whether a line under the answers says that they are the first ones, or who is missing. */
  const noted = () => isFirstOnly(props.decision) || hasLeftOut(reading().responses);
  const plan = () => planRows(items().map(textOf), props.room.width, props.room.height - (noted() ? NOTE_LINE : 0), { restElsewhere: noted() });
  /** What stands on that line before who is missing. */
  const before = () => [plan().rest > 0 ? `and ${plan().rest} more` : "", isFirstOnly(props.decision) ? "First answers" : ""].filter(Boolean).join(" · ");
  const form = () => {
    const { responses } = reading();
    return hasLeftOut(responses) && safeWidth(before(), 12) + PROMPT_SPACE + leftOutWidth(responses, "parts") <= props.room.width ? "parts" : "count";
  };
  return (
    <If
      when={!isMissing(reading()) && props.decision.kind !== "scale"}
      else={
        <SplitFace {...props}>
          {({ height }) => (
            <If when={ofKind(props.decision, "scale")}>{(scale) => <ScaleBars decision={scale()} height={height - UNDER_BARS} />}</If>
          )}
        </SplitFace>
      }
    >
      <View class="flex-1 justify-between">
        <If
          when={answersOf(props.decision).length > 0}
          else={<FigureFace widget={props.widget} simulation={props.simulation} results={props.results} drop={props.drop} width={props.room.width} />}
        >
          <ShareList items={items()} plan={plan()} restElsewhere={noted()} />
          <If when={noted()}>
            <View class="flex-row items-center" style={{ gap: PROMPT_SPACE }}>
              <If when={before() !== ""}>
                <Text class={`${captionText} shrink-0 tabular-nums text-muted-foreground`}>{before()}</Text>
              </If>
              <View class="min-w-0 flex-1">
                <LeftOutLine responses={reading().responses} form={form()} />
              </View>
            </View>
          </If>
        </If>
      </View>
    </If>
  );
}

export function DecisionsFace(props: FaceProps) {
  const { outcome } = props.widget;
  if (outcome === null) return <AllOutcomes {...props} />;
  return <If when={props.results.decisions[outcome]}>{(decision) => <OneOutcome {...props} decision={decision()} />}</If>;
}
