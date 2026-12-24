import { computed, Text, View } from "nsh";
import type { Decision, Responses } from "../../../../api/types";
import { captionText, counted, Cut, exact, grown, safeWidth, shareAndCount, textWidth } from "../../../../ui";
import { known, scaleRange } from "../../../../viz/format";
import { binName } from "../../../../viz/Histogram";
import { hasLeftOut, ifLeftOut, type LeftOutForm, LeftOutLine, leftOutWidth } from "../../../../viz/LeftOut";
import { DotOnLine } from "../../../../viz/marks";
import { planHeight, planLists, planRows, type RowPlan } from "../../../../viz/share-rows";
import { answersOf, isFirstOnly, meanOf, noOutcomes, ofKind, readDecision, type Scale, sinceFirstMean } from "../../words/decisions";
import { isMissing, sinceFirstAnswers } from "../../words/reading";
import { captionLine, type FaceProps, FigureFace, Foot, FOOT_GAP, Nothing, ShareList, SplitFace, textLine, textOf } from "../parts";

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
      accessibilityLabel={props.decision.distribution.filter((bin) => bin.count > 0).map((bin) => `${binName(bin)}: ${bin.count}`).join(", ")}
      style={{ gap: ENDS_GAP }}
    >
      <View class="flex-row items-end gap-0.5 border-b border-tick" style={{ height: props.height }}>
        <Each of={props.decision.distribution} key={(_, index) => index}>
          {(bin) => <View class="flex-1 rounded-t-(--radius-tick) bg-mark" style={{ height: (bin().count / most()) * (props.height - 1) }} />}
        </Each>
      </View>
      <View class="flex-row justify-between gap-3">
        <Cut class={`${captionText} min-w-0 shrink tabular-nums text-muted-foreground`}>{exact(props.decision.min)}</Cut>
        <Cut class={`${captionText} min-w-0 shrink tabular-nums text-muted-foreground`}>{exact(props.decision.max)}</Cut>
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
  return safeWidth(promptOf(decision), grown(12)) > width - beside ? 2 : 1;
}

/** One outcome of the large widget: its question and what people answered. */
function DecisionPart(props: { decision: Decision; running: boolean; plan: RowPlan; width: number }) {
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
              <LeftOutLine responses={responses()} form={besideForm(responses())} atEnd />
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
            {(scale) => <ScaleLine decision={scale()} width={props.width} />}
          </If>
        }
      >
        {(reason) => <Text class="text-sm text-foreground">{reason()}</Text>}
      </If>
    </View>
  );
}

/** How wide the little scale of a mean is, and the space on both of its sides. */
const TRACK = 40;
const TRACK_GAP = 10;

const meanText = (decision: Scale): string => `${exact(meanOf(decision) ?? 0)} ${scaleRange(decision)} on average`;
/** How far a mean moved: in fewer words where they do not fit beside it, and on a line of its own where those do not either, so that neither is cut. */
function changeBeside(decision: Scale, width: number): { text: string; stacked: boolean } {
  const whole = sinceFirstMean(decision);
  const fits = (text: string) => textWidth(meanText(decision), grown(13)) + TRACK_GAP * 2 + textWidth(text, grown(12)) <= width;
  const beside = [whole, whole.replace(sinceFirstAnswers, "since first answers")].find(fits);
  return beside === undefined ? { text: whole, stacked: true } : { text: beside, stacked: false };
}

/** The mean of a scale and how far it moved, with where it lies between the ends in what they leave. */
function ScaleLine(props: { decision: Scale; width: number }) {
  const stacked = () => changeBeside(props.decision, props.width).stacked;
  const change = () => changeBeside(props.decision, props.width).text;
  const hasTrack = () =>
    safeWidth(meanText(props.decision), grown(13)) + TRACK_GAP * 2 + TRACK + (stacked() ? 0 : TRACK_GAP + safeWidth(change(), grown(12))) <= props.width;
  const at = (mean: number) => (mean - props.decision.min) / Math.max(1e-9, props.decision.max - props.decision.min);
  return (
    <If when={known(meanOf(props.decision))}>
      {(mean) => (
        <View>
          <View class="flex-row items-center" style={{ height: textLine(), gap: TRACK_GAP }}>
            <Text class="shrink-0 text-sm tabular-nums text-foreground">{meanText(props.decision)}</Text>
            <View class="flex-1" />
            <If when={hasTrack()}>
              <DotOnLine at={at(mean().value)} width={TRACK} />
            </If>
            <If when={stacked() ? null : change()}>
              {(text) => <Cut class={`${captionText} min-w-0 shrink tabular-nums text-foreground`}>{text()}</Cut>}
            </If>
          </View>
          <If when={stacked()}>
            <Cut class={`${captionText} tabular-nums text-foreground`}>{change()}</Cut>
          </If>
        </View>
      )}
    </If>
  );
}

const SHOWN_OUTCOMES = 4;
/** How many of its answers an outcome shows, but for one of them: a single one does not say how people divided. */
const LEAST_ANSWERS = 2;
const PART_GAP = 14;
const MOST_PART_GAP = 32;
const PROMPT_GAP = 6;
/** Between a question and who is missing from it. */
const PROMPT_SPACE = 12;
/** The lines under the lists, each with the space over it: how many outcomes are left, and who is missing from one. */
const restFoot = (): number => captionLine() + FOOT_GAP;
const noteLine = (): number => captionLine() + FOOT_GAP;
/** The space between the bars of a scale and its ends, and the least over the bars. */
const ENDS_GAP = 4;
const BARS_SPACE = 7;
/** What of the height the bars of a scale leave free. */
const besidesBars = (): number => BARS_SPACE + ENDS_GAP + captionLine();

/** How the answers of each outcome are laid out, and how far apart, when together with their questions they have `height`. */
function plansFor(decisions: readonly Decision[], running: boolean, width: number, height: number): { plans: RowPlan[]; gap: number; free: number } {
  const prompts = decisions.reduce((sum, decision) => sum + promptLines(decision, running, width) * captionLine() + PROMPT_GAP, 0);
  const lists = decisions.map((decision) => (isMissing(readDecision(decision, running)) ? [] : asItems(decision).map(textOf)));
  // A scale, or a reason why there is nothing, is one line, or two where the scale's change needs its own.
  const lines = decisions.reduce((sum, decision, at) => {
    if (lists[at].length > 0) return sum;
    const scale = isMissing(readDecision(decision, running)) ? null : ofKind(decision, "scale");
    return sum + textLine() + (scale && changeBeside(scale, width).stacked ? captionLine() : 0);
  }, 0);
  const gaps = decisions.length - 1;
  const plans = planLists(lists, width, height - prompts - lines - PART_GAP * gaps);
  const left = height - prompts - lines - plans.reduce((sum, plan) => sum + planHeight(plan), 0);
  // What is left over parts the outcomes, up to where they would fall apart.
  const gap = gaps === 0 ? 0 : Math.max(PART_GAP, Math.min(MOST_PART_GAP, Math.floor(left / gaps)));
  return { plans, gap, free: left - gap * gaps };
}

function AllOutcomes(props: FaceProps) {
  const running = () => props.simulation.status === "running";
  const all = () => props.results.decisions;
  /** As many outcomes as there is room for with enough of their answers. */
  const planned = computed(() => {
    for (let count = Math.min(SHOWN_OUTCOMES, all().length); ; count--) {
      const shown = all().slice(0, count);
      const planned = plansFor(shown, running(), props.room.width, props.room.height - (count < all().length ? restFoot() : 0));
      if (count <= 1 || planned.plans.filter(({ forms, rest }) => rest > 0 && forms.length < LEAST_ANSWERS).length <= 1) return { ...planned, shown };
    }
  });
  const rest = () => all().length - planned().shown.length;
  /** How many outcomes are left, or, where there is room, what the shares are out of, as under the themes. */
  const foot = () => {
    if (rest() > 0) return `and ${counted(rest(), "more outcome", "more outcomes")}`;
    const { plans, free } = planned();
    return free >= restFoot() && plans.some(({ forms }) => forms.length > 0) ? "Share of people who answered" : "";
  };
  return (
    <If when={all().length > 0} else={<Nothing>{noOutcomes}</Nothing>}>
      <View class="flex-1 justify-between">
        <View style={{ gap: planned().gap }}>
          <Each of={planned().shown} key={(decision) => decision.outcomeId}>
            {(decision, index) => <DecisionPart decision={decision()} running={running()} plan={planned().plans[index()]} width={props.room.width} />}
          </Each>
        </View>
        <If when={foot()}>{(text) => <Foot>{text()}</Foot>}</If>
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
  const plan = () => planRows(items().map(textOf), props.room.width, props.room.height - (noted() ? noteLine() : 0), { restElsewhere: noted() });
  /** What stands on that line before who is missing. */
  const before = () => [plan().rest > 0 ? `and ${plan().rest} more` : "", isFirstOnly(props.decision) ? "First answers" : ""].filter(Boolean).join(" · ");
  const form = () => {
    const { responses } = reading();
    return hasLeftOut(responses) && safeWidth(before(), grown(12)) + PROMPT_SPACE + leftOutWidth(responses, "parts") <= props.room.width ? "parts" : "count";
  };
  return (
    <If
      when={!isMissing(reading()) && props.decision.kind !== "scale"}
      else={
        <SplitFace {...props}>
          {({ height }) => (
            <If when={isFirstOnly(props.decision) ? null : ofKind(props.decision, "scale")}>{(scale) => <ScaleBars decision={scale()} height={height - besidesBars()} />}</If>
          )}
        </SplitFace>
      }
    >
      <View class="flex-1 justify-between">
        <If
          when={answersOf(props.decision).length > 0}
          else={<FigureFace {...props} />}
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
