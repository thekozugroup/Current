import { computed, Text, View } from "nsh";
import type { Decision, Responses } from "../../../../api/types";
import { captionText, counted, percent, plain, signed } from "../../../../ui";
import { Cut, textWidth } from "../../../../viz/Cut";
import { leftOutOf, leftOutText, scaleRange } from "../../../../viz/format";
import { hasLeftOut, LeftOutLine } from "../../../../viz/LeftOut";
import { planLists, planRows, type RowPlan } from "../../../../viz/share-rows";
import { type FaceProps, FigureFace, Foot, Nothing, ShareList, SplitFace, textOf } from "../parts";
import { answersOf, inShort, isFirstOnly, isMissing, meanOf, readDecision } from "../readings";

const asItems = (decision: Decision) =>
  answersOf(decision).map(({ name, share }) => ({ name, share: share.share, value: `${percent(share.share)} · ${share.count}` }));

/** At most five options, and what is left of them as one more. */
function withOther(decision: Decision): { name: string; share: number; value: string }[] {
  const answers = answersOf(decision);
  if (answers.length <= 6) return asItems(decision);
  const other = answers.slice(5);
  const count = other.reduce((sum, { share }) => sum + share.count, 0);
  const share = other.reduce((sum, one) => sum + one.share.share, 0);
  return [...asItems(decision).slice(0, 5), { name: "Other", share, value: `${percent(share)} · ${count}` }];
}

/** How many people gave each answer on a scale, without its numbers. */
function ScaleBars(props: { decision: Extract<Decision, { kind: "scale" }>; height: number }) {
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

/** The room for who is missing beside a question, which takes the rest of the line. */
function leftOutWidth(responses: Responses, whole = false): number {
  const text = !responses.inDoubt ? leftOutText(responses) : whole ? `${leftOutOf(responses)}: ${leftOutText(responses)}` : leftOutOf(responses);
  return 24 + Math.ceil(textWidth(text, 12) * 1.08);
}

type Scale = Extract<Decision, { kind: "scale" }>;

/** A question of the large widget, which says when only the first answers to it are shown. */
const promptOf = (decision: Decision): string => `${isFirstOnly(decision) ? "First answers: " : ""}${decision.prompt}`;

/** How many lines a question takes beside who is missing from it. */
function promptLines(decision: Decision, running: boolean, width: number): number {
  const reading = readDecision(decision, running);
  const beside = !isMissing(reading) && hasLeftOut(reading.responses) ? leftOutWidth(reading.responses) + PROMPT_SPACE : 0;
  return textWidth(promptOf(decision), 12) * 1.08 > width - beside ? 2 : 1;
}

/** One outcome of the large widget: its question and what people answered. */
function DecisionPart(props: { decision: Decision; running: boolean; plan: RowPlan }) {
  const reading = () => readDecision(props.decision, props.running);
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : null;
  };
  return (
    <View style={{ gap: PROMPT_GAP }}>
      <View class="flex-row items-start" style={{ gap: PROMPT_SPACE }}>
        <Cut class={`min-w-0 flex-1 ${captionText} text-muted-foreground`} lines={2}>{promptOf(props.decision)}</Cut>
        <If when={missing() === null && hasLeftOut(reading().responses)}>
          <View style={{ width: leftOutWidth(reading().responses!) }}>
            <LeftOutLine responses={reading().responses} form={reading().responses!.inDoubt ? "count" : "parts"} />
          </View>
        </If>
      </View>
      <If when={missing() === null} else={<Text class="text-sm text-foreground">{missing()!}</Text>}>
        <If when={props.decision.kind !== "scale"} else={<ScaleLine decision={props.decision as Scale} />}>
          <If
            when={answersOf(props.decision).length > 0}
            else={<Text class="text-sm text-foreground">{`${props.decision.kind === "open" ? props.decision.answered : 0} answers in people\u2019s own words`}</Text>}
          >
            <ShareList items={asItems(props.decision)} plan={props.plan} />
          </If>
        </If>
      </If>
    </View>
  );
}

/** Where the mean lies between the ends of a scale. */
function ScaleLine(props: { decision: Extract<Decision, { kind: "scale" }> }) {
  const mean = () => meanOf(props.decision)!;
  const at = () => (mean() - props.decision.min) / Math.max(1e-9, props.decision.max - props.decision.min);
  return (
    <View class="h-4 flex-row items-center gap-2.5">
      <Cut class="min-w-0 flex-1 text-sm tabular-nums text-foreground">{`${plain(mean())} ${scaleRange(props.decision)} on average`}</Cut>
      <View accessibilityElementsHidden class="h-2 w-10 justify-center">
        <View class="h-px bg-track" />
        <View class="absolute top-0 size-2 rounded-full bg-foreground" style={{ left: `${at() * 80}%` }} />
      </View>
      <If when={props.decision.change !== null}>
        <Text class={`${captionText} shrink-0 tabular-nums text-foreground`}>{`${signed(props.decision.change!, 1)} since ${inShort}`}</Text>
      </If>
    </View>
  );
}

const SHOWN_OUTCOMES = 4;
const PART_GAP = 14;
const PROMPT = 15;
const PROMPT_GAP = 6;
/** Between a question and who is missing from it. */
const PROMPT_SPACE = 12;
const LINE = 16;
/** The line under the answers of the medium widget, with the space over it. */
const NOTE_LINE = 19;

/** How the answers of each outcome are laid out when together with their questions they have `height`. */
function plansFor(decisions: readonly Decision[], running: boolean, width: number, height: number): RowPlan[] {
  const prompts = decisions.reduce((sum, decision) => sum + promptLines(decision, running, width) * PROMPT + PROMPT_GAP, 0);
  const lists = decisions.map((decision) => (isMissing(readDecision(decision, running)) ? [] : asItems(decision).map(textOf)));
  // A scale, or a reason why there is nothing, is one line.
  const lines = lists.filter((items) => items.length === 0).length * LINE;
  return planLists(lists, width, height - prompts - lines - PART_GAP * (decisions.length - 1));
}

export function DecisionsFace(props: FaceProps) {
  const running = () => props.simulation.status === "running";
  const all = () => props.results.decisions;
  if (props.widget.outcome === null) {
    const shown = () => all().slice(0, SHOWN_OUTCOMES);
    const rest = () => all().length - shown().length;
    const plans = computed(() => plansFor(shown(), running(), props.room.width, props.room.height - (rest() > 0 ? 24 : 0)));
    return (
      <If
        when={all().length > 0}
        else={<Nothing>No outcomes were defined for this simulation</Nothing>}
      >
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
  const decision = () => all()[props.widget.outcome!];
  const reading = () => readDecision(decision(), running());
  const items = () => withOther(decision());
  /** Whether a line under the answers says that they are the first ones, or who is missing. */
  const noted = () => isFirstOnly(decision()) || hasLeftOut(reading().responses);
  const plan = () => planRows(items().map(textOf), props.room.width, props.room.height - (noted() ? NOTE_LINE : 0), { restElsewhere: noted() });
  /** What stands on that line before who is missing. */
  const before = () => [plan().rest > 0 ? `and ${plan().rest} more` : "", isFirstOnly(decision()) ? "First answers" : ""].filter(Boolean).join(" \u00b7 ");
  const form = () => {
    const { responses } = reading();
    return hasLeftOut(responses) && textWidth(before(), 12) * 1.08 + PROMPT_SPACE + leftOutWidth(responses, true) <= props.room.width ? "parts" : "count";
  };
  return (
    <If
      when={!isMissing(reading()) && decision().kind !== "scale"}
      else={
        <SplitFace {...props}>
          {({ height }) => (
            <If when={decision().kind === "scale"}>
              <ScaleBars decision={decision() as Extract<Decision, { kind: "scale" }>} height={height - 26} />
            </If>
          )}
        </SplitFace>
      }
    >
      <View class="flex-1 justify-between">
        <If
          when={answersOf(decision()).length > 0}
          else={<FigureFace {...props} width={props.room.width} />}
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

