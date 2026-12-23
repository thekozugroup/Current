import { Text, View } from "nsh";
import type { PostView, Results, Simulation } from "../../../api/types";
import { Button } from "../../../ui";
import {
  bandNames, bandOf, duration, intervalText, isEmpty, nobodyAnswered, nobodyFelt, ofTotal, percent, pointName, roundName, shareText, signed,
  whole, decimal,
} from "../../../viz/format";
import { StanceMark } from "../../../viz/marks";
import { StackedBar } from "../../../viz/OpinionChart";
import { ScoreLine } from "../../../viz/ScoreLine";
import { Cell, DataTable, HeadCell, TableLine } from "../../../viz/DataTable";
import { providers } from "../../../state/providers";
import type { RunStore } from "../run-store";
import { drewText } from "../dashboard/drew";
import { furthest } from "../dashboard/furthest";
import { sinceFirst } from "../dashboard/readings";
import { FlowTable } from "./Flows";
import { Absent, Detail, EndpointWords, Part } from "./Detail";

function Lines(props: { lines: string[] }) {
  return (
    <View class="gap-1">
      <Each of={props.lines}>
        {(line) => <Text class="select-text text-sm leading-5 tabular-nums text-foreground">{line()}</Text>}
      </Each>
    </View>
  );
}

/** Support, first and last, with its interval. */
export function Support(props: { results: Results }) {
  const support = () => props.results.support;
  const last = () => props.results.opinion.at(-1);
  const barLabel = (name: string, bands: Results["support"]["latest"]) =>
    `${name}: ${shareText(bands.support)} support, ${shareText(bands.neutral)} neutral, ${shareText(bands.oppose)} oppose`;
  return (
    <Detail>
      <View class="gap-6">
        <If when={props.results.opinion.length > 1}>
          <Part title="First answers">
            <StackedBar bands={support().baseline} label={barLabel("First answers", support().baseline)} />
          </Part>
        </If>
        <Part title={last() ? pointName(last()!) : "Latest answers"}>
          <StackedBar bands={support().latest} label={barLabel(last() ? pointName(last()!) : "Latest answers", support().latest)} />
        </Part>
        <Lines
          lines={[
            isEmpty(support().latest.support)
              ? `${nobodyAnswered}.`
              : `Support: ${shareText(support().latest.support)}, ${intervalText(support().latest.support)}.`,
            ...(support().change === null ? [] : [`${sinceFirst(support().change!)}.`]),
          ]}
        />
      </View>
    </Detail>
  );
}

/** Mean sentiment at every point of the run. */
export function Sentiment(props: { results: Results }) {
  const now = () => props.results.sentiment;
  const feeling = (score: number | null) => (score === null ? "None" : signed(score));
  const points = () => props.results.opinion;
  return (
    <Detail>
      <View class="gap-5">
        <If when={now().mean !== null} else={<Absent>{`${nobodyFelt}.`}</Absent>}>
          <Text class="text-2xl font-semibold tabular-nums text-foreground">
            {signed(now().mean!)}
            <Text class="text-sm font-normal text-muted-foreground">{` ${(now().label ?? "").toLowerCase()}`}</Text>
          </Text>
        </If>
        <If when={points().length > 1 && points().some((point) => point.meanSentiment !== null)}>
          <ScoreLine
            height={120}
            values={points().map((point) => point.meanSentiment)}
            label={`Sentiment. ${points().map((point) => `${pointName(point)}: ${feeling(point.meanSentiment)}`).join(", ")}`}
          />
          <DataTable label="Sentiment at each point">
            <TableLine head>
              <HeadCell class="flex-1">Point</HeadCell>
              <HeadCell class="w-[120px]" align="right">Mean sentiment</HeadCell>
            </TableLine>
            <Each of={points()} key={(point) => `${point.stage}-${point.round}`}>
              {(point) => (
                <TableLine>
                  <Cell class="flex-1">{pointName(point())}</Cell>
                  <Cell class="w-[120px]" align="right">{feeling(point().meanSentiment)}</Cell>
                </TableLine>
              )}
            </Each>
          </DataTable>
        </If>
      </View>
    </Detail>
  );
}

const scoreLine = (name: string, { score, label }: Results["consensus"]): string =>
  score === null ? `${name}: ${label.toLowerCase()}.` : `${name}: ${decimal(score, 2)}, ${label.toLowerCase()}.`;

/** Whether people agree, and whether those who do not are two camps. */
export function Agreement(props: { results: Results }) {
  const lines = () => {
    const { consensus, polarization } = props.results;
    return [
      scoreLine("Agreement", consensus),
      ...(consensus.note ? [consensus.note] : []),
      scoreLine("Polarization", polarization),
      ...(polarization.note ? [polarization.note] : []),
    ];
  };
  return (
    <If when={props.results.consensus.score !== null} else={<Absent>{`${nobodyAnswered}.`}</Absent>}>
      <Detail>
        <Lines lines={lines()} />
      </Detail>
    </If>
  );
}

/** Who went from which view to which, and who went furthest. */
export function Changed(props: { results: Results; run: RunStore; missing: string; onShowPerson: (agentId: string) => void }) {
  props.run.needGraph();
  const minds = () => props.results.mindsChanged;
  const moved = () => furthest(props.run.graph());
  return (
    <If when={minds() !== null && !isEmpty(minds()!.changed)} else={<Absent>{minds() === null ? props.missing : `${nobodyAnswered}.`}</Absent>}>
      <Detail>
        <View class="gap-6">
          <Lines
            lines={[
              `${ofTotal(minds()!.changed)} people ended with another view: ${percent(minds()!.changed.share)}, ${intervalText(minds()!.changed)}.`,
              ...(minds()!.noise ? [`${ofTotal(minds()!.noise!)} gave another view when they were asked twice before the discussion.`] : []),
              ...(minds()!.detectable === false ? ["That is no more than answer noise, so the discussion may have changed nothing."] : []),
            ]}
          />
          <FlowTable minds={minds()!} />
          <If when={moved().length > 0}>
            <Part title="Who moved furthest">
              <DataTable label="Who moved furthest">
                <Each of={moved()} key={(person) => person.id}>
                  {(person) => (
                    <TableLine>
                      <View class="-ml-3 min-w-0 flex-1 items-start">
                        <Button label={person().name} look="quiet" onPress={() => props.onShowPerson(person().id)} />
                      </View>
                      <Stance value={person().from} />
                      <Text class="text-sm text-muted-foreground">to</Text>
                      <Stance value={person().to} />
                    </TableLine>
                  )}
                </Each>
              </DataTable>
            </Part>
          </If>
        </View>
      </Detail>
    </If>
  );
}

function Stance(props: { value: number }) {
  return (
    <View class="w-[116px] flex-row items-center gap-1.5">
      <StanceMark stance={props.value} />
      <Text class="flex-1 text-sm text-muted-foreground">{bandNames[bandOf(props.value)]}</Text>
      <Text class="text-sm tabular-nums text-foreground">{signed(props.value)}</Text>
    </View>
  );
}

/** The posts others answered and reacted to most. */
export function Posts(props: { posts: PostView[] | null; missing: string; onShowPerson: (agentId: string) => void }) {
  return (
    <If when={(props.posts?.length ?? 0) > 0} else={<Absent>{props.missing}</Absent>}>
      <View>
        <Each of={props.posts ?? []} key={(post) => post.id}>
          {(post, index) => (
            <View class={`gap-1.5 py-4 ${index() === 0 ? "pt-0" : "border-t border-border"}`}>
              <Text class="select-text text-sm leading-5 text-foreground">{`\u201c${post().content}\u201d`}</Text>
              <View class="flex-row items-center gap-1.5">
                <StanceMark stance={post().stance} />
                <Text class="min-w-0 flex-1 text-[12px] leading-[15px] tabular-nums text-muted-foreground">
                  {`${post().agentName}, ${post().occupation.toLowerCase()}, ${roundName(post().round)} · ${drewText(post())}`}
                </Text>
                <Button label="Show person" look="quiet" onPress={() => props.onShowPerson(post().agentId)} />
              </View>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}

/** The model, the calls and the time. */
export function RunDetails(props: { simulation: Simulation; plannedCalls: number | null }) {
  const lines = (): [string, string][] => {
    const { config, model, usage, sample } = props.simulation;
    if (sample) return [["Model", "None. This example was written by hand."]];
    const endpoint = providers().find((provider) => provider.id === config.providerId);
    const planned = props.plannedCalls;
    return [
      ["Endpoint", endpoint ? endpoint.name : "No longer in Settings"],
      ["Model", model || config.model || "Not set"],
      ["Temperature", config.temperature === null ? "The model's own" : String(config.temperature)],
      ["Model calls", whole(usage.calls)],
      ...(planned === null ? [] : [["Calls estimated before the run", whole(planned)] as [string, string]]),
      ["Calls that failed", `${whole(usage.failedCalls)}${usage.calls > 0 ? `, ${percent(usage.failedCalls / usage.calls)}` : ""}`],
      ["Tokens in", whole(usage.promptTokens)],
      ["Tokens out", whole(usage.completionTokens)],
      ["Time", duration(usage.durationMs)],
    ];
  };
  const failure = () => (props.simulation.status === "failed" ? props.simulation.error : null);
  return (
    <View class="gap-5">
      <If when={failure() !== null}>
        <Part title="Why it failed">
          <Text class="max-w-[640px] select-text text-sm leading-5 text-foreground">{failure()!}</Text>
          <EndpointWords text={props.simulation.remoteText} />
        </Part>
      </If>
      <DataTable label="Run details">
        <Each of={lines()} key={([name]) => name}>
          {(line) => (
            <TableLine>
              <Cell class="w-[240px]" muted>{line()[0]}</Cell>
              <Cell class="min-w-0 flex-1">{line()[1]}</Cell>
            </TableLine>
          )}
        </Each>
      </DataTable>
    </View>
  );
}

