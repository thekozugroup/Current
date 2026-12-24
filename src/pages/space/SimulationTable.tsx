import { List, signal, Text, View, type ViewRef } from "nsh";
import { isGoing } from "../../api/status";
import type { Headline, Responses, SimulationSummary } from "../../api/types";
import { askFor } from "../../state/arrival";
import { openSimulation } from "../../state/router";
import { Button, changeText, counted, Cut, grown, markSize, notSavedYet, people, RoundTicks, StatusDot, statusNames } from "../../ui";
import { Cell, DataTable, HeadCell, TableLine, TableLink, WideCell } from "../../viz/DataTable";
import { dayText, endedEarly, isEmpty, leftOut, leftOutOf, notToUse, phaseText, shareText } from "../../viz/format";
import { Bar } from "../../viz/marks";
import { sinceFirstAnswers } from "../simulation/words/reading";
import { beCareful, Caution, hasLeftOut } from "../../viz/LeftOut";
import { chanceNote, isSupportNoise, mayBeChance } from "../../viz/noise";

/** How wide the columns between the name, which takes what is left, and the counts are. */
interface Columns {
  bar: boolean;
  support: number;
  change: number;
  sentiment: number | null;
  choice: number | null;
  /** All of them with the gaps between them. */
  all: number;
}
const narrow: Columns = { bar: false, support: 104, change: 84, sentiment: null, choice: null, all: 200 };
const wide: Columns = { bar: true, support: 156, change: 84, sentiment: 72, choice: 116, all: 464 };
/** From this width on there is room for all of them beside a name of about thirty letters. */
const WIDE = 880;
/** These hold their heads with room to spare, as the fonts of some systems are wider. */
const COUNT = 50;
const FINISHED = 66;
/** How many simulations a space opens with. */
const SHOWN = 20;
/** How high a row is with one line in each cell, until it is drawn. */
const ROW = 41;

/** The numbers of a run that has ended. */
const measured = ({ headline, status }: SimulationSummary): Headline | null => (status === "running" ? null : headline);
/** How far a run without numbers is, or why there are none. */
const stateText = ({ status, progress, endUnsaved, error }: SimulationSummary): string =>
  endUnsaved ? notSavedYet : error ?? (status === "running" ? phaseText(progress) : statusNames[status]);
/** Whether the engine says so. A run from before it was stored does not say, and shows its numbers. */
const isUnusable = (simulation: SimulationSummary): boolean => measured(simulation)?.unusable === true;
/** The numbers of a row that can be shown as a result. */
const shownNumbers = (simulation: SimulationSummary): Headline | null => (isUnusable(simulation) ? null : measured(simulation));
/** What a run that ended early says under its name. */
const earlyText = (simulation: SimulationSummary): string =>
  `${statusNames[simulation.status]}${isUnusable(simulation) ? "" : ", numbers are partial"}`;
const changeOf = ({ supportChange }: Headline): string => (supportChange === null ? "" : changeText(supportChange));
/** The answer most people chose, that several share the first place, or that nobody chose clearly. Empty without a question that has one. */
const topChoice = ({ topDecision, topDecisionResponses }: Headline): string =>
  topDecision?.option ?? (topDecisionResponses === null ? "" : topDecisionResponses.clear > 0 ? "Tied" : "None clear");
const finishedText = ({ finishedAt }: SimulationSummary): string => (finishedAt === null ? "" : dayText(finishedAt));

/** What the cells of a row say, in short sentences. */
export function spokenRow(simulation: SimulationSummary): string {
  const numbers = measured(simulation);
  const missing = (responses: Responses | null) =>
    hasLeftOut(responses) ? `, ${responses.inDoubt ? `${beCareful.toLowerCase()}, ` : ""}${leftOut(responses)} left out` : "";
  const results = (): (string | false | null | undefined)[] => {
    if (!numbers) return [stateText(simulation)];
    const early = endedEarly(simulation.status) && earlyText(simulation);
    if (numbers.unusable) return [notToUse, early, missingIn(numbers, wide)?.text];
    return [
      early,
      `Support ${shareText(numbers.support)}${missing(numbers.supportResponses)}`,
      changeOf(numbers) && `${changeOf(numbers)} ${sinceFirstAnswers}${isSupportNoise(numbers) ? `, ${mayBeChance}` : ""}`,
      numbers.sentimentLabel && `Sentiment ${numbers.sentimentLabel.toLowerCase()}${missing(numbers.sentimentResponses)}`,
      topChoice(numbers) && `Top choice: ${topChoice(numbers)}${missing(numbers.topDecisionResponses)}`,
    ];
  };
  const size = `${people(simulation.populationSize)}, ${counted(simulation.rounds, "round", "rounds")}`;
  const finished = finishedText(simulation);
  return [...results(), size, finished && `Finished ${finished}`]
    .filter((text) => !!text)
    .map((text) => `${String(text).replace(/\.$/, "")}.`)
    .join(" ");
}

/** The end of a row whose simulation has no numbers, or none to go by. */
function State(props: { simulation: SimulationSummary; columns: Columns }) {
  return (
    <WideCell width={props.columns.all}>
      <If when={isGoing(props.simulation)}>
        <RoundTicks progress={props.simulation.progress} />
      </If>
      <If
        when={isUnusable(props.simulation)}
        else={<Cut class="min-w-0 flex-1 text-sm text-subtle-foreground">{stateText(props.simulation)}</Cut>}
      >
        <View class="min-w-0 flex-1">
          <Caution>{notToUse}</Caution>
        </View>
      </If>
    </WideCell>
  );
}

/** The people missing from the results of a row that are on screen: how many at most, and whether that puts one in doubt. */
export function missingIn(headline: Headline, columns: Pick<Columns, "sentiment" | "choice">): { text: string; inDoubt: boolean } | null {
  const shown = [
    headline.supportResponses,
    columns.sentiment !== null && headline.sentimentLabel !== null ? headline.sentimentResponses : null,
    columns.choice !== null ? headline.topDecisionResponses : null,
  ].filter((one) => one !== null);
  const [most] = [...shown].sort((a, b) => leftOut(b) - leftOut(a));
  if (!hasLeftOut(most)) return null;
  const same = shown.every((one) => leftOut(one) === leftOut(most));
  return { text: `${same ? "" : "Up to "}${leftOutOf(most)}`, inDoubt: shown.some(({ inDoubt }) => inDoubt) };
}

/** Who is missing from the results of a row, said once under its name. A row that must not be used has its caution already. */
function Missing(props: { headline: Headline; columns: Columns }) {
  return (
    <If when={missingIn(props.headline, props.columns)}>
      {(missing) => (
        <If when={missing().inDoubt && !props.headline.unusable} else={<Text class="text-xs text-subtle-foreground">{missing().text}</Text>}>
          <Caution>{missing().text}</Caution>
        </If>
      )}
    </If>
  );
}

function Numbers(props: { headline: Headline; columns: Columns }) {
  return (
    <>
      <WideCell width={props.columns.support}>
        <If when={props.columns.bar && !isEmpty(props.headline.support)}>
          <Bar share={props.headline.support.share} class="w-10" />
        </If>
        <Text class="min-w-0 flex-1 text-sm tabular-nums text-foreground">{shareText(props.headline.support)}</Text>
      </WideCell>
      <WideCell width={props.columns.change}>
        <View class="min-w-0 flex-1">
          <Text class="text-sm tabular-nums text-foreground">{changeOf(props.headline)}</Text>
          <If when={isSupportNoise(props.headline)}>
            <Text class="text-xs text-subtle-foreground">{chanceNote}</Text>
          </If>
        </View>
      </WideCell>
      <If when={props.columns.sentiment}>
        {(width) => (
          <WideCell width={width()}>
            <Text class="min-w-0 flex-1 text-sm text-foreground">{props.headline.sentimentLabel ?? "None"}</Text>
          </WideCell>
        )}
      </If>
      <If when={props.columns.choice}>
        {(width) => (
          <WideCell width={width()}>
            <Text class="min-w-0 flex-1 text-sm text-foreground">{topChoice(props.headline)}</Text>
          </WideCell>
        )}
      </If>
    </>
  );
}

/** A simulation, which the row opens. */
function SimulationRow(props: { simulation: SimulationSummary; columns: Columns; ref?: (row: ViewRef) => void }) {
  return (
    <TableLink
      ref={(row) => props.ref?.(row)}
      label={`Open ${props.simulation.name}`}
      description={spokenRow(props.simulation)}
      onPress={() => {
        askFor("page", props.simulation.id);
        openSimulation(props.simulation.id);
      }}
    >
      <View class="min-w-0 flex-1 flex-row items-center gap-2.5">
        <View class={markSize}>
          <If when={props.simulation.status !== "completed"}>
            <StatusDot status={props.simulation.status} endUnsaved={props.simulation.endUnsaved} />
          </If>
        </View>
        <View class="min-w-0 flex-1">
          <Text class="text-sm font-medium text-foreground">{props.simulation.name}</Text>
          <If when={endedEarly(props.simulation.status) && measured(props.simulation)}>
            <Text class="text-xs text-subtle-foreground">{earlyText(props.simulation)}</Text>
          </If>
          <If when={measured(props.simulation)}>
            {(headline) => <Missing headline={headline()} columns={props.columns} />}
          </If>
        </View>
      </View>
      <If when={shownNumbers(props.simulation)} else={<State simulation={props.simulation} columns={props.columns} />}>
        {(headline) => <Numbers headline={headline()} columns={props.columns} />}
      </If>
      <Cell width={COUNT} align="right">{String(props.simulation.populationSize)}</Cell>
      <Cell width={COUNT} align="right">{String(props.simulation.rounds)}</Cell>
      <Cell width={FINISHED} class="pl-2" muted>{finishedText(props.simulation)}</Cell>
    </TableLink>
  );
}

/**
 * The simulations of a space side by side, each with its result or where its run stands. A space can have any number of
 * them: the page opens on the first `SHOWN`, so that the comparison under them is near and stays in its place. Of the
 * others, which come on demand, only the rows near the window are built.
 */
export function SimulationTable(props: { spaceId: string; simulations: SimulationSummary[] }) {
  const width = signal(0);
  const columns = () => (width() >= grown(WIDE) ? wide : narrow);
  /** The space whose others were asked for. The next one opens on its first again. */
  const asked = signal<string | null>(null);
  const whole = () => asked() === props.spaceId;
  const rest = () => props.simulations.slice(SHOWN);
  /** The row in the place of the button takes its focus. */
  let takesFocus = false;
  const showRest = () => {
    takesFocus = true;
    asked.set(props.spaceId);
  };
  const focusFirst = (row: ViewRef) => {
    if (takesFocus) setTimeout(() => row.focus(), 0);
    takesFocus = false;
  };
  return (
    <View onLayout={({ bounds }) => width.set(bounds.size.width)}>
      <DataTable label="Simulations in this space">
        <TableLine head>
          <HeadCell class="flex-1">Name</HeadCell>
          <HeadCell width={columns().support}>Support</HeadCell>
          <HeadCell width={columns().change}>Change</HeadCell>
          <If when={columns().sentiment}>{(column) => <HeadCell width={column()}>Sentiment</HeadCell>}</If>
          <If when={columns().choice}>{(column) => <HeadCell width={column()}>Top choice</HeadCell>}</If>
          <HeadCell width={COUNT} align="right">People</HeadCell>
          <HeadCell width={COUNT} align="right">Rounds</HeadCell>
          <HeadCell width={FINISHED} class="pl-2">Finished</HeadCell>
        </TableLine>
        <Each of={props.simulations.slice(0, SHOWN)} key={(simulation) => simulation.id}>
          {(simulation) => <SimulationRow simulation={simulation()} columns={columns()} />}
        </Each>
        <If when={whole()}>
          <List viewport="parent" each={rest()} keyExtractor={(simulation) => simulation.id} estimatedItemSize={grown(ROW)}>
            {(simulation) => <SimulationRow simulation={simulation()} columns={columns()} ref={focusFirst} />}
          </List>
        </If>
      </DataTable>
      <If when={!whole() && rest().length > 0}>
        <View class="items-start pt-2">
          <Button
            look="quiet"
            flush="start"
            testID="show-rest"
            label={`Show ${counted(rest().length, "more simulation", "more simulations")}`}
            onPress={showRest}
          />
        </View>
      </If>
    </View>
  );
}
