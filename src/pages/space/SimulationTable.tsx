import { Text, View } from "nsh";
import type { Headline, Responses, SimulationSummary } from "../../api/types";
import { openSimulation } from "../../state/router";
import { RoundTicks, StatusDot, statusNames, changeText } from "../../ui";
import { Cell, DataTable, HeadCell, TableLine, TableLink, WideCell } from "../../viz/DataTable";
import { dayText, endedEarly, phaseText, isEmpty, shareText } from "../../viz/format";
import { Bar } from "../../viz/marks";
import { Cut } from "../../viz/Cut";
import { LeftOutLine } from "../../viz/LeftOut";

const support = "w-[104px] @[860px]:w-[170px]";
const change = "w-[78px]";
const sentiment = "hidden w-[100px] pl-1 @[860px]:flex";
const choice = "hidden w-[120px] @[860px]:flex";
const people = "w-[48px]";
const rounds = "w-[48px]";
/** As wide as the columns from Support to Top choice with the gaps between them. */
const state = "w-[194px] @[860px]:w-[504px]";
const finished = "w-[68px] pl-2";

/** The end of a row whose simulation has no numbers yet: how far it is, or why there are none. */
function State(props: { simulation: SimulationSummary }) {
  const text = () => {
    const { status, progress, error } = props.simulation;
    if (status === "running") return phaseText(progress);
    return error ?? statusNames[status];
  };
  return (
    <WideCell class={state}>
      <If when={props.simulation.status === "running"}>
        <RoundTicks progress={props.simulation.progress} />
      </If>
      <Cut class="min-w-0 flex-1 text-sm text-subtle-foreground">{text()}</Cut>
    </WideCell>
  );
}

/** Who is missing from the number above it. */
function Missing(props: { responses: Responses | null }) {
  return <LeftOutLine responses={props.responses} form="count" />;
}

function Numbers(props: { headline: Headline }) {
  return (
    <>
      <WideCell class={support}>
        <If when={!isEmpty(props.headline.support)}>
          <Bar share={props.headline.support.share} class="hidden w-14 @[860px]:flex" />
        </If>
        <View class="min-w-0 flex-1">
          <Text class="text-sm tabular-nums text-foreground">{shareText(props.headline.support)}</Text>
          <Missing responses={props.headline.supportResponses} />
        </View>
      </WideCell>
      <Cell class={change} align="right">
        {props.headline.supportChange === null ? "" : changeText(props.headline.supportChange)}
      </Cell>
      <Cell class={sentiment}>{props.headline.sentimentLabel ?? "None"}</Cell>
      <WideCell class={choice}>
        <View class="min-w-0 flex-1">
          <Text class="text-sm text-foreground">{props.headline.topDecision?.option ?? ""}</Text>
          <Missing responses={props.headline.topDecisionResponses} />
        </View>
      </WideCell>
    </>
  );
}

const finishedText = ({ finishedAt }: SimulationSummary): string => (finishedAt === null ? "" : dayText(finishedAt));

/** The simulations of a space side by side, each with its result or where its run stands. */
export function SimulationTable(props: { simulations: SimulationSummary[] }) {
  /** The numbers of a run that has ended. */
  const measured = ({ headline, status }: SimulationSummary) => (status === "running" ? null : headline);
  return (
    <DataTable label="Simulations in this space">
      <TableLine head>
        <HeadCell class="flex-1">Name</HeadCell>
        <HeadCell class={support}>Support</HeadCell>
        <HeadCell class={change} align="right">Change</HeadCell>
        <HeadCell class={sentiment}>Sentiment</HeadCell>
        <HeadCell class={choice}>Top choice</HeadCell>
        <HeadCell class={people} align="right">People</HeadCell>
        <HeadCell class={rounds} align="right">Rounds</HeadCell>
        <HeadCell class={finished}>Finished</HeadCell>
      </TableLine>
      <Each of={props.simulations} key={(simulation) => simulation.id}>
        {(simulation) => (
          <TableLink label={`Open ${simulation().name}`} onPress={() => openSimulation(simulation().id)}>
            <View class="min-w-0 flex-1 flex-row items-center gap-2.5">
              <View class="w-[7px]">
                <If when={simulation().status !== "completed"}>
                  <StatusDot status={simulation().status} />
                </If>
              </View>
              <View class="min-w-0 flex-1">
                <Text class="text-sm font-medium text-foreground">{simulation().name}</Text>
                <If when={endedEarly(simulation().status)}>
                  <Text class="text-xs text-subtle-foreground">
                    {`${statusNames[simulation().status]}, numbers are partial`}
                  </Text>
                </If>
              </View>
            </View>
            <If when={measured(simulation())} else={<State simulation={simulation()} />}>
              {(headline) => <Numbers headline={headline()} />}
            </If>
            <Cell class={people} align="right">{String(simulation().populationSize)}</Cell>
            <Cell class={rounds} align="right">{String(simulation().rounds)}</Cell>
            <Cell class={finished} muted>
              {finishedText(simulation())}
            </Cell>
          </TableLink>
        )}
      </Each>
    </DataTable>
  );
}
