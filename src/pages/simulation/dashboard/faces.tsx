/** What the medium and large widgets draw. The small ones are all a `FigureFace`. */
import { Canvas, Text, View, type JSX } from "nsh";
import type { Band, Decision, PostView, SegmentResult } from "../../../api/types";
import { opinionSummary, spreadLabels, bandCenters } from "../../../viz/chart-geometry";
import {
  bandNames, bandOf, bandOrder, counted, emotionNames, intervalText, ofTotal, percent, plain, pointName, roundName, scaleRange,
  isEmpty, nobodyAnswered, positionNames, positionOf, shareText, signed, signedPoints,
  whole, decimal,
} from "../../../viz/format";
import { Bar, BandMark, StanceMark } from "../../../viz/marks";
import { BandBar, drawBands, OpinionChart } from "../../../viz/OpinionChart";
import { ScoreLine } from "../../../viz/ScoreLine";
import { providers } from "../../../state/providers";
import { FlowTable } from "../overview/Flows";
import { drewText } from "./drew";
import { furthest } from "./furthest";
import { type FaceProps, FigureFace, Foot, Nothing, ShareList, SplitFace } from "./parts";
import {
  answersOf, asOf, attentionShare, checksOf, isFirstOnly, isMissing, meanOf, movesOf, readDecision, readTrust, reasonFor, tonesOf,
} from "./readings";
import { Cut } from "../../../viz/Cut";

/** The three shares of one point under each other's marks: "▲ 14". */
function BandCounts(props: { name: string; full: string; bands: FaceProps["results"]["support"]["latest"] }) {
  return (
    <View
      accessible
      accessibilityLabel={`${props.full}: ${bandOrder.map((band) => `${ofTotal(props.bands[band])} ${bandNames[band].toLowerCase()}`).join(", ")}`}
      class="gap-1.5"
    >
      <View class="flex-row items-center gap-2.5">
        <Cut class="min-w-0 flex-1 text-[12px] leading-[15px] text-muted-foreground">{props.name}</Cut>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band) => (
            <View class="flex-row items-center gap-1">
              <BandMark band={band()} size={8} />
              <Text class="text-[12px] leading-[15px] tabular-nums text-foreground">{String(props.bands[band()].count)}</Text>
            </View>
          )}
        </Each>
      </View>
      <BandBar bands={props.bands} class="h-3" />
    </View>
  );
}

function SupportFace(props: FaceProps) {
  const support = () => props.results.support;
  return (
    <SplitFace {...props}>
      {() => (
        <View class="gap-3">
          <If when={support().change !== null || props.results.opinion.length > 1}>
            <BandCounts name="First" full="First answers" bands={support().baseline} />
          </If>
          <BandCounts name="Latest" full={pointName(props.results.opinion.at(-1)!)} bands={support().latest} />
          <Foot>{intervalText(support().latest.support)}</Foot>
        </View>
      )}
    </SplitFace>
  );
}

const feeling = (score: number | null): string => (score === null ? "None" : signed(score));

function SentimentFace(props: FaceProps) {
  const points = () => props.results.opinion;
  const ends = () => [points()[0], points().at(-1)!];
  return (
    <SplitFace {...props}>
      {({ height }) => (
        <If
          when={points().length > 1}
          else={<Foot>From −1, very negative, to +1</Foot>}
        >
          <View class="gap-1.5">
            <ScoreLine
              height={height - 38}
              values={points().map((point) => point.meanSentiment)}
              label={`Sentiment. ${points().map((point) => `${pointName(point)}: ${feeling(point.meanSentiment)}`).join(", ")}`}
            />
            <View class="flex-row justify-between gap-2">
              <Each of={ends()} key={(_, index) => index}>
                {(point, index) => (
                  <View class={index() === 0 ? "" : "items-end"}>
                    <Text class="text-[12px] leading-[15px] font-medium tabular-nums text-foreground">{feeling(point().meanSentiment)}</Text>
                    <Text class="text-[12px] leading-[15px] text-muted-foreground">{pointName(point())}</Text>
                  </View>
                )}
              </Each>
            </View>
          </View>
        </If>
      )}
    </SplitFace>
  );
}

function ScoreTrack(props: { name: string; score: number | null; label: string }) {
  return (
    <View class="gap-1.5">
      <View class="flex-row items-baseline gap-2">
        <Text class="text-sm text-foreground">{props.name}</Text>
        <Cut class="min-w-0 flex-1 text-right text-[12px] leading-4 tabular-nums text-muted-foreground">{props.score === null ? props.label : `${props.label}, ${decimal(props.score, 2)}`}</Cut>
      </View>
      <If when={props.score !== null}>
        <Bar share={props.score!} class="self-stretch" />
      </If>
    </View>
  );
}

function AgreementFace(props: FaceProps) {
  return (
    <SplitFace {...props}>
      {() => (
        <View class="gap-2.5">
          <ScoreTrack name="Polarization" {...props.results.polarization} />
          <Cut class="text-[12px] leading-[15px] text-muted-foreground" lines={4}>Agreement falls as views spread. Polarization rises only when people gather in two opposed camps.</Cut>
        </View>
      )}
    </SplitFace>
  );
}

function MoveList(props: { moves: { name: string; count: number }[]; limit: number }) {
  return (
    <View class="gap-2">
      <Each of={props.moves.slice(0, props.limit)} key={(move) => move.name}>
        {(move) => (
          <View class="flex-row items-baseline gap-2">
            <Cut class="min-w-0 flex-1 text-sm text-foreground">{move().name}</Cut>
            <Text class="text-sm font-medium tabular-nums text-foreground">{String(move().count)}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

function ChangedFace(props: FaceProps) {
  const minds = () => props.results.mindsChanged!;
  const moves = () => movesOf(minds());
  if (props.widget.size === "medium") {
    return (
      <SplitFace {...props}>
        {() => (
          <If when={moves().length > 0} else={<Foot>Nobody ended in another view</Foot>}>
            <View class="gap-2.5">
              <MoveList moves={moves()} limit={3} />
              <Foot>{intervalText(minds().changed)}</Foot>
            </View>
          </If>
        )}
      </SplitFace>
    );
  }
  props.run.needGraph();
  return (
    <If when={props.results.mindsChanged !== null} else={<Nothing>{reasonFor("changed", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1 justify-between gap-3">
        <Text class="text-[32px] font-semibold leading-[36px] tabular-nums text-foreground">
          {String(minds().changed.count)}
          <Text class="text-sm font-normal text-muted-foreground">{` of ${minds().changed.total} · ${percent(minds().changed.share)}`}</Text>
        </Text>
        <FlowTable minds={minds()} />
        <View class="gap-1.5">
          <Foot>Moved furthest</Foot>
          <Each of={furthest(props.run.graph()).slice(0, Math.max(1, Math.floor((props.room.height - 218) / 22)))} key={(one) => one.name}>
            {(one) => (
              <View class="flex-row items-center gap-1.5">
                <Cut class="min-w-0 flex-1 text-sm text-foreground">{one().name}</Cut>
                <StanceMark stance={one().from} />
                <Text class="text-[12px] leading-4 tabular-nums text-muted-foreground">{`${signed(one().from)} to ${signed(one().to)}`}</Text>
                <StanceMark stance={one().to} />
              </View>
            )}
          </Each>
        </View>
      </View>
    </If>
  );
}

/** The latest shares under a chart, one column for each view. */
function BandLegend(props: { bands: FaceProps["results"]["support"]["latest"] }) {
  return (
    <View class="flex-row gap-2">
      <Each of={[...bandOrder]} key={(band) => band}>
        {(band) => (
          <View class="min-w-0 flex-1 gap-0.5">
            <View class="flex-row items-center gap-1.5">
              <BandMark band={band()} />
              <Text class="text-sm font-medium text-foreground">{bandNames[band()]}</Text>
            </View>
            <Cut class="text-[12px] leading-[15px] tabular-nums text-muted-foreground">{shareText(props.bands[band()])}</Cut>
          </View>
        )}
      </Each>
    </View>
  );
}

const END_COLUMN = 104;
const EDGE = 1;

function OpinionFace(props: FaceProps) {
  const points = () => props.results.opinion;
  const last = () => points().at(-1)!;
  const tops = () => spreadLabels(bandCenters(last().bands).map((center) => center * props.room.height), 17, 0, props.room.height);
  const nothing = () => (points().length < 2 ? reasonFor("opinion", props.simulation, props.results) : null);
  const answered = () => points().some(({ bands }) => !isEmpty(bands.support));
  return (
    <If when={answered() || points().length === 0} else={<Nothing>{nobodyAnswered}</Nothing>}>
      <If
        when={nothing() === null}
        else={
          <View class="flex-1 justify-end gap-3">
            <Text class="text-sm text-muted-foreground">{`${nothing()}. These are the first answers.`}</Text>
            <If when={points().length === 1}>
              <BandBar bands={last().bands} class={props.widget.size === "large" ? "h-7" : "h-5"} />
              <BandLegend bands={last().bands} />
            </If>
          </View>
        }
      >
        <If
          when={props.widget.size === "large"}
          else={
            <View role="image" accessibilityLabel={opinionSummary(points())} class="flex-1 flex-row gap-3">
              <Canvas
                class="min-w-0 flex-1"
                draw={(cx, { width, height }) => {
                  const step = (width - EDGE * 2) / (points().length - 1);
                  drawBands(cx, points(), points().map((_, index) => EDGE + index * step), height, "card");
                }}
              />
              <View style={{ width: END_COLUMN }}>
                <Each of={[...bandOrder]} key={(band) => band}>
                  {(band, index) => (
                    <View class="absolute inset-x-0 flex-row items-center gap-1.5" style={{ top: tops()[index()] - 8 }}>
                      <BandMark band={band()} />
                      <Text class="min-w-0 flex-1 text-sm text-foreground">{bandNames[band()]}</Text>
                      <Text class="text-sm font-medium tabular-nums text-foreground">{isEmpty(last().bands.support) ? "None" : percent(last().bands[band()].share)}</Text>
                    </View>
                  )}
                </Each>
              </View>
            </View>
          }
        >
          <View class="flex-1 justify-between">
            <OpinionChart embedded surface="card" points={points()} height={props.room.height - 30 - 44} />
            <BandLegend bands={last().bands} />
          </View>
        </If>
      </If>
    </If>
  );
}

/* Decisions */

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
          {(bin) => <View class="flex-1 rounded-t-[3px] bg-subtle-foreground" style={{ height: (bin().count / most()) * (props.height - 1) }} />}
        </Each>
      </View>
      <View class="flex-row justify-between gap-3">
        <Cut class="min-w-0 shrink text-[12px] leading-[15px] tabular-nums text-muted-foreground">{plain(props.decision.min)}</Cut>
        <Cut class="min-w-0 shrink text-[12px] leading-[15px] tabular-nums text-muted-foreground">{plain(props.decision.max)}</Cut>
      </View>
    </View>
  );
}

/** One outcome of the large widget: its question and what most people answered. */
function DecisionPart(props: { decision: Decision; running: boolean; rows: number }) {
  const reading = () => readDecision(props.decision, props.running);
  const missing = () => {
    const now = reading();
    return isMissing(now) ? now.missing : null;
  };
  return (
    <View class="gap-1.5 overflow-hidden">
      <Cut class="text-[12px] leading-[15px] text-muted-foreground">{`${isFirstOnly(props.decision) ? "First answers: " : ""}${props.decision.prompt}`}</Cut>
      <If when={missing() === null} else={<Text class="text-sm text-foreground">{missing()!}</Text>}>
        <If
          when={props.decision.kind === "scale"}
          else={
            <If
              when={answersOf(props.decision).length > 0}
              else={<Text class="text-sm text-foreground">{`${props.decision.kind === "open" ? props.decision.answered : 0} answers in people's own words`}</Text>}
            >
              <View class="gap-[5px]">
                <Each of={asItems(props.decision).slice(0, props.rows)} key={(item) => item.name}>
                  {(item) => (
                    <View class="h-4 flex-row items-center gap-2.5">
                      <Cut class="min-w-0 flex-1 text-sm text-foreground">{item().name}</Cut>
                      <Bar share={item().share} class="w-16" />
                      <Text class="w-[58px] text-right text-[12px] leading-4 tabular-nums text-foreground">{item().value}</Text>
                    </View>
                  )}
                </Each>
              </View>
            </If>
          }
        >
          <ScaleLine decision={props.decision as Extract<Decision, { kind: "scale" }>} />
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
      <View accessibilityElementsHidden class="h-2 w-16 justify-center">
        <View class="h-px bg-track" />
        <View class="absolute top-0 size-2 rounded-full bg-foreground" style={{ left: `${at() * 87.5}%` }} />
      </View>
      <Text class="w-[58px] text-right text-[12px] leading-4 tabular-nums text-foreground">
        {props.decision.change === null ? "" : signed(props.decision.change, 1)}
      </Text>
    </View>
  );
}

const SHOWN_OUTCOMES = 4;
const PART_GAP = 14;

const PART_TITLE = 16;
const PART_ROW = 21;

/** How many answers of each outcome fit into `height`: one each, and then one more in turn while there is room. */
function rowsFor(decisions: readonly Decision[], height: number): number[] {
  const wanted = decisions.map((decision) => Math.max(1, answersOf(decision).length));
  const rows = wanted.map(() => 1);
  let left = height - decisions.length * (PART_TITLE + PART_ROW) - PART_GAP * (decisions.length - 1);
  for (let changed = true; changed; ) {
    changed = false;
    rows.forEach((count, index) => {
      if (count >= wanted[index] || left < PART_ROW) return;
      rows[index]++;
      left -= PART_ROW;
      changed = true;
    });
  }
  return rows;
}

function DecisionsFace(props: FaceProps) {
  const running = () => props.simulation.status === "running";
  const all = () => props.results.decisions;
  if (props.widget.outcome === null) {
    const shown = () => all().slice(0, SHOWN_OUTCOMES);
    const rest = () => all().length - shown().length;
    const rows = () => rowsFor(shown(), props.room.height - (rest() > 0 ? 24 : 0));
    return (
      <If
        when={all().length > 0}
        else={<Nothing>No outcomes were defined. In a copy of this simulation, add them under Outcomes in its setup.</Nothing>}
      >
        <View class="flex-1 justify-between">
          <View style={{ gap: PART_GAP }}>
            <Each of={shown()} key={(decision) => decision.outcomeId}>
              {(decision, index) => <DecisionPart decision={decision()} running={running()} rows={rows()[index()]} />}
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
  return (
    <If
      when={!isMissing(readDecision(decision(), running())) && decision().kind !== "scale"}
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
          else={<FigureFace widget={props.widget} simulation={props.simulation} results={props.results} run={props.run} />}
        >
          <ShareList items={withOther(decision())} height={props.room.height - (isFirstOnly(decision()) ? 18 : 0)} />
          <If when={isFirstOnly(decision())}>
            <Foot>First answers</Foot>
          </If>
        </If>
      </View>
    </If>
  );
}

/* Themes, tone, segments, people and posts */

const leans: Record<Band, string> = { support: "leans support", neutral: "mixed", oppose: "leans oppose" };

function ThemesFace(props: FaceProps) {
  const items = () => props.results.themes.items;
  const large = () => props.widget.size === "large";
  const quote = () => items()[0]?.quotes[0];
  return (
    <If when={items().length > 0} else={<Nothing>{reasonFor("themes", props.simulation, props.results)}</Nothing>}>
      <If
        when={large()}
        else={
          <View class="flex-1 justify-between">
            <ShareList
              height={props.room.height - 21}
              items={items().slice(0, 3).map(({ title, authors }) => ({ name: title, share: authors.share, value: percent(authors.share) }))}
            />
            <Foot>{items().length > 3 ? `Share of the people who posted, ${items().length - 3} more themes` : "Share of the people who posted"}</Foot>
          </View>
        }
      >
        <View class="flex-1 justify-between gap-3">
          <View class="gap-[7px]">
            <Each of={items().slice(0, 6)} key={(theme) => theme.id}>
              {(theme) => (
                <View class="flex-row items-center gap-2">
                  <View class="size-[9px]">
                    <If when={theme().lean !== null}>
                      <BandMark band={bandOf(theme().lean!)} label={leans[bandOf(theme().lean!)]} />
                    </If>
                  </View>
                  <Cut class="min-w-0 flex-1 text-sm text-foreground">{theme().title}</Cut>
                  <Bar share={theme().authors.share} class="w-14" />
                  <Text class="w-[30px] text-right text-[12px] leading-4 tabular-nums text-foreground">{percent(theme().authors.share)}</Text>
                </View>
              )}
            </Each>
            <Foot>{items().every(({ lean }) => lean === null) ? "Share of the people who posted" : "Share of the people who posted, and how they lean"}</Foot>
          </View>
          <If when={!!quote()}>
            <QuoteLines text={quote()!.text} by={quote()!.agentName} stance={quote()!.stance} detail={items()[0].title} lines={3} />
          </If>
        </View>
      </If>
    </If>
  );
}

function QuoteLines(props: { text: string; by: string; stance: number | null; detail: string; lines: number; grow?: boolean }) {
  return (
    <View class={`gap-1 ${props.grow ? "flex-1 justify-between" : ""}`}>
      <Cut class="text-sm leading-[18px] text-foreground" lines={props.lines}>{`\u201c${props.text}\u201d`}</Cut>
      <View class="flex-row items-center gap-1.5">
        <StanceMark stance={props.stance} />
        <Cut class="min-w-0 flex-1 text-[12px] leading-[15px] tabular-nums text-muted-foreground">{`${props.by}, ${props.detail}`}</Cut>
      </View>
    </View>
  );
}

function ToneFace(props: FaceProps) {
  const items = () =>
    tonesOf(props.results).slice(0, 5).map(({ emotion, share }) => ({ name: emotionNames[emotion], share: share.share, value: `${percent(share.share)} · ${share.count}` }));
  const now = () => asOf(props.simulation, props.results);
  return (
    <View class="flex-1 justify-between">
      <ShareList items={items()} height={props.room.height - (now() ? 20 : 0)} />
      <If when={now() !== null}><Foot>{now()!}</Foot></If>
    </View>
  );
}

const supportText = ({ countsOnly, bands }: SegmentResult): string =>
  isEmpty(bands.support) ? "None" : countsOnly ? ofTotal(bands.support) : `${percent(bands.support.share)} · ${bands.support.count}`;

function SegmentsFace(props: FaceProps) {
  const segments = () => props.results.segments;
  const small = () => segments().some((segment) => segment.countsOnly);
  const silent = () => segments().some(({ bands, sentiment }) => isEmpty(bands.support) || sentiment === null);
  return (
    <If
      when={segments().length > 1 && segments().some(({ bands }) => !isEmpty(bands.support))}
      else={<Nothing>{segments().length > 1 ? nobodyAnswered : "This population is not divided into segments"}</Nothing>}
    >
      <If
        when={props.widget.size === "large"}
        else={
          <View class="flex-1 justify-between">
            <ShareList
              height={props.room.height - 21}
              items={segments().map((segment) => ({
                name: segment.name,
                share: segment.countsOnly ? segment.bands.support.count / Math.max(1, segment.bands.support.total) : segment.bands.support.share,
                value: supportText(segment),
              }))}
            />
            <Foot>{asOf(props.simulation, props.results) ?? "People who support the statement"}</Foot>
          </View>
        }
      >
        <View class="flex-1 justify-between">
          <View class="gap-1.5">
            <View class="flex-row gap-2">
              <View class="flex-1" />
              <Text class="w-[62px] text-right text-[12px] leading-[15px] text-muted-foreground">Support</Text>
              <Text class="w-[60px] text-right text-[12px] leading-[15px] text-muted-foreground">Sentiment</Text>
              <Text class="w-[48px] text-right text-[12px] leading-[15px] text-muted-foreground">Change</Text>
            </View>
            <Each of={segments().slice(0, 8)} key={(segment) => segment.id}>
              {(segment) => (
                <View class="flex-row items-center gap-2 border-t border-border pt-1.5">
                  <Cut class="min-w-0 flex-1 text-sm text-foreground">{segment().name}</Cut>
                  <Text class="w-[62px] text-right text-sm tabular-nums text-foreground">{supportText(segment())}</Text>
                  <Text class="w-[60px] text-right text-sm tabular-nums text-foreground">{feeling(segment().sentiment)}</Text>
                  <Text class="w-[48px] text-right text-sm tabular-nums text-foreground">
                    {segment().countsOnly || segment().supportChange === null ? "–" : signedPoints(segment().supportChange!)}
                  </Text>
                </View>
              )}
            </Each>
          </View>
          <Foot>
            {segments().length > 8 ? `and ${segments().length - 8} more` : silent() ? "None: nobody there gave a clear answer" : small() ? "Under 10 people: counts, no change" : "Change in points since the first answers"}
          </Foot>
        </View>
      </If>
    </If>
  );
}

function VoicesFace(props: FaceProps) {
  const top = () => props.results.voices.top;
  const large = () => props.widget.size === "large";
  const together = () => attentionShare(top().reduce((sum, { score }) => sum + score, 0), props.results);
  return (
    <If when={top().length > 0} else={<Nothing>{reasonFor("voices", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1 justify-between">
        <View class={large() ? "gap-3.5" : "gap-2.5"}>
          <Each of={top().slice(0, large() ? 6 : 3)} key={(voice) => voice.agentId}>
            {(voice) => (
              <View class="flex-row items-center gap-2">
                <View class="size-[9px]"><StanceMark stance={voice().stance} /></View>
                <View class="min-w-0 flex-1">
                  <Cut class="text-sm text-foreground">{voice().name}</Cut>
                  <If when={large()}>
                    <Cut class="text-[12px] leading-[15px] text-muted-foreground">{voice().occupation}</Cut>
                  </If>
                </View>
                <Text class="text-[12px] leading-4 text-muted-foreground">{positionNames[positionOf(voice().stance)]}</Text>
                <Text class="w-[34px] text-right text-sm tabular-nums text-foreground">{percent(attentionShare(voice().score, props.results))}</Text>
              </View>
            )}
          </Each>
        </View>
        <Foot>
          {large() ? `Together they drew ${percent(together())} of all replies and reactions` : (asOf(props.simulation, props.results) ?? "Share of all replies and reactions")}
        </Foot>
      </View>
    </If>
  );
}

function PostsFace(props: FaceProps) {
  props.run.needNotable();
  const posts = () => props.run.notable() ?? [];
  const large = () => props.widget.size === "large";
  const why = () => {
    if (props.run.notable() === null) return "Reading the posts";
    return props.simulation.status === "running" ? reasonFor("posts", props.simulation, props.results) : "No post drew a reply or a reaction";
  };
  const when = (post: PostView) => {
    const name = roundName(post.round);
    return `${name}: ${drewText(post)}`;
  };
  return (
    <If when={posts().length > 0} else={<Nothing>{why()}</Nothing>}>
      <View class="flex-1">
        <Each of={posts().slice(0, large() ? 3 : 1)} key={(post) => post.id}>
          {(post, index) => (
            <View class={large() ? (index() === 0 ? "pb-3" : "border-t border-border py-3") : "flex-1"}>
              <QuoteLines text={post().content} by={post().agentName} stance={post().stance} detail={when(post())} lines={large() ? 3 : 4} grow={!large()} />
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}

function ActivityFace(props: FaceProps) {
  const rounds = () => props.results.engagement.rounds;
  const most = () => Math.max(1, ...rounds().map((round) => round.posts + round.replies));
  return (
    <SplitFace {...props}>
      {({ height }) => (
        <View
          role="image"
          accessibilityLabel={rounds().map((round) => `Round ${round.round}: ${round.posts} posts, ${round.replies} replies`).join(". ")}
          class="gap-1"
        >
          <View class="flex-row items-end gap-1 border-b border-tick" style={{ height: height - 38 }}>
            <Each of={rounds()} key={(round) => round.round}>
              {(round) => (
                <View class="flex-1 items-center gap-0.5">
                  <View class="w-full max-w-5 rounded-[3px] bg-tick" style={{ height: (round().replies / most()) * (height - 41) }} />
                  <View class="w-full max-w-5 rounded-t-[3px] bg-subtle-foreground" style={{ height: (round().posts / most()) * (height - 41) }} />
                </View>
              )}
            </Each>
          </View>
          <View class="flex-row justify-between">
            <Text class="text-[12px] leading-[15px] text-muted-foreground">Round 1</Text>
            <If when={rounds().length > 1}>
              <Text class="text-[12px] leading-[15px] tabular-nums text-muted-foreground">{`Round ${rounds().at(-1)!.round}`}</Text>
            </If>
          </View>
          <View class="flex-row items-center gap-1.5">
            <View class="size-2 rounded-[2px] bg-tick" />
            <Text class="text-[12px] leading-[15px] text-muted-foreground">Replies</Text>
            <View class="ml-2 size-2 rounded-[2px] bg-subtle-foreground" />
            <Text class="text-[12px] leading-[15px] text-muted-foreground">Posts</Text>
          </View>
        </View>
      )}
    </SplitFace>
  );
}

/* What stands behind it */

function CheckLine(props: { name: string; value: string }) {
  return (
    <View class="flex-row items-baseline gap-3">
      <Cut class="min-w-0 flex-1 text-sm text-foreground">{props.name}</Cut>
      <Text class="text-sm font-medium tabular-nums text-foreground">{props.value}</Text>
    </View>
  );
}

function TrustFace(props: FaceProps) {
  const checks = () => checksOf(props.results, props.simulation.sample);
  // Each takes its name, its reason and the space to the next.
  const fits = () => Math.max(1, Math.floor((props.room.height - 60) / 39));
  if (props.widget.size === "medium") {
    return (
      <SplitFace {...props}>
        {() => (
          <View class="gap-2.5">
            <Each of={checks().slice(0, 4)} key={(check) => check.name}>
              {(check) => <CheckLine name={check().name} value={check().value} />}
            </Each>
          </View>
        )}
      </SplitFace>
    );
  }
  return (
    <View class="flex-1 justify-between">
      <View class="gap-1">
        <Cut class="text-[13px] font-medium leading-[17px] text-foreground" lines={2}>{`${readTrust(props.results).word}: ${readTrust(props.results).reason}`}</Cut>
      </View>
      <View class="gap-2">
        <Each of={checks().slice(0, fits())} key={(check) => check.name}>
          {(check) => (
            <View>
              <CheckLine name={check().name} value={check().value} />
              <Cut class="text-[12px] leading-[15px] text-muted-foreground">{check().why}</Cut>
            </View>
          )}
        </Each>
      </View>
      <If when={checks().length > fits()}><Foot>{`and ${checks().length - fits()} more`}</Foot></If>
    </View>
  );
}

function ReportFace(props: FaceProps) {
  const report = () => props.results.report;
  const large = () => props.widget.size === "large";
  const findings = () => report()!.findings.slice(0, 5);
  // The findings take a line each, the headline two, and the rest is the summary's.
  const lines = () => {
    const taken = large() ? 44 + findings().length * 23 + 40 : 44;
    return Math.max(2, Math.floor((props.room.height - taken) / 18));
  };
  return (
    <If when={report() !== null} else={<Nothing>{reasonFor("report", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1 justify-between">
        <View class="gap-1.5">
          <Cut class="text-sm font-semibold leading-[17px] text-foreground" lines={large() ? 2 : 1}>{report()!.headline}</Cut>
          <Cut class="text-sm leading-[18px] text-foreground" lines={lines()}>{report()!.summary}</Cut>
        </View>
        <View class="gap-2.5">
        <If when={large()}>
          <View class="gap-1.5 border-t border-border pt-2.5">
            <Each of={findings()} key={(finding) => finding.title}>
              {(finding) => (
                <View class="flex-row items-center gap-2">
                  <View class="h-px w-2 bg-subtle-foreground" />
                  <Cut class="min-w-0 flex-1 text-sm text-foreground">{finding().title}</Cut>
                </View>
              )}
            </Each>
          </View>
        </If>
        <Text class="text-[12px] font-medium leading-[15px] text-primary">Read report</Text>
        </View>
      </View>
    </If>
  );
}

function RunFace(props: FaceProps) {
  const lines = (): [string, string][] => {
    const { config, model, usage } = props.simulation;
    const endpoint = providers().find((provider) => provider.id === config.providerId)?.name;
    const planned = props.run.plannedCalls();
    return [
      ["Endpoint", endpoint ?? "No longer in Settings"],
      ["Model", model || config.model || "Not set"],
      ["Tokens in", whole(usage.promptTokens)],
      ["Tokens out", whole(usage.completionTokens)],
      ...(planned === null ? [] : [["Estimated calls", whole(planned)] as [string, string]]),
    ];
  };
  return (
    <SplitFace {...props}>
      {() => (
        <View class="gap-1.5">
          <Each of={lines()} key={([name]) => name}>
            {(line) => (
              <View class="flex-row items-baseline gap-2">
                <Text class="text-[12px] leading-[15px] text-muted-foreground">{line()[0]}</Text>
                <Cut class="min-w-0 flex-1 text-right text-[12px] leading-[15px] tabular-nums text-foreground">{line()[1]}</Cut>
              </View>
            )}
          </Each>
        </View>
      )}
    </SplitFace>
  );
}

const faces: Record<FaceProps["widget"]["kind"], (props: FaceProps) => JSX.Element> = {
  support: SupportFace,
  sentiment: SentimentFace,
  agreement: AgreementFace,
  changed: ChangedFace,
  opinion: OpinionFace,
  decisions: DecisionsFace,
  themes: ThemesFace,
  tone: ToneFace,
  segments: SegmentsFace,
  voices: VoicesFace,
  posts: PostsFace,
  activity: ActivityFace,
  trust: TrustFace,
  report: ReportFace,
  run: RunFace,
};

/** What a widget shows under its title. */
export function Face(props: Omit<FaceProps, "results"> & { results: FaceProps["results"] | null }) {
  const plain = () => props.widget.size === "small" || props.results === null;
  return (
    <If
      when={plain()}
      else={<Drawn {...props} results={props.results!} />}
    >
      <FigureFace widget={props.widget} simulation={props.simulation} results={props.results} run={props.run} />
    </If>
  );
}

function Drawn(props: FaceProps) {
  // A widget that takes another size is a new widget, so what it is does not change here.
  const Kind = faces[props.widget.kind];
  return <Kind {...props} />;
}

