import { Text, View } from "nsh";
import { ChevronDown, ChevronUp } from "nsh-icon-lucide";
import type { Results, Simulation } from "../../../api/types";
import { askFor } from "../../../state/arrival";
import { openSetup, setTab } from "../../../state/router";
import { Button, captionText, controlHeight, counted, Cut, grown, IconButton, people } from "../../../ui";
import { leftOut } from "../../../viz/format";
import { Caution, hasLeftOut, LeftOutLine } from "../../../viz/LeftOut";
import { readDecision } from "../words/decisions";
import { isMissing, type Missing, type Reading } from "../words/reading";
import { readingOf } from "../words/readings";
import { asOf, reasonFor, sampleModel } from "../words/run";

/* What went in, a line for each kind */

const oneLine = (text: string): string => text.replace(/\s+/g, " ").trim();

/** The model a run used, or the one it is set to use, and where it runs. */
function modelLine({ config, model, providerName, sample }: Simulation): string {
  if (sample) return sampleModel;
  const name = model || config.model;
  if (!name) return "No model chosen";
  return providerName ? `${name} through ${providerName}` : name;
}

function peopleLine({ config }: Simulation): string {
  const { size, segments } = config.population;
  if (segments.length < 2) return people(size);
  return `${people(size)} in ${segments.length} segments: ${segments.map(({ name }) => name).join(", ")}`;
}

/** What the news is and when it comes, the earliest first. */
const eventsLine = ({ config }: Simulation): string =>
  [...config.events].sort((a, b) => a.round - b.round).map(({ round, content }) => `Round ${round}: ${oneLine(content)}`).join(" · ");

/** The kinds of input a simulation has. What the person wrote to be asked, varied and told is read in full, so it may take a second line. */
export function inputLines(simulation: Simulation): { label: string; text: string; lines: number }[] {
  const { config, proposition } = simulation;
  return [
    { label: "Question", text: config.question, lines: 2 },
    { label: "Statement", text: proposition, lines: 2 },
    { label: "Background", text: oneLine(config.context), lines: 1 },
    { label: "Factors", text: config.factors.map(({ name, value }) => `${name}: ${value}`).join(" · "), lines: 2 },
    { label: "People", text: peopleLine(simulation), lines: 1 },
    { label: "Events", text: eventsLine(simulation), lines: 2 },
    { label: "Model", text: `${modelLine(simulation)}, ${counted(config.rounds, "round", "rounds")}`, lines: 1 },
  ].filter(({ text }) => text !== "");
}

function Inputs(props: { simulation: Simulation }) {
  return (
    <View class="gap-1.5">
      <Each of={inputLines(props.simulation)} key={({ label }) => label}>
        {(line) => (
          <View class="flex-row items-baseline gap-3">
            <Text class={`${captionText} shrink-0 text-muted-foreground`} style={{ width: grown(80) }}>{line().label}</Text>
            <Cut stop class="min-w-0 flex-1 text-sm text-foreground" lines={line().lines}>{line().text}</Cut>
          </View>
        )}
      </Each>
    </View>
  );
}

/* What came of it, in the words of the Overview */

/** Support in the same words as its widget. */
const supportReading = (simulation: Simulation, results: Results | null): Reading | Missing =>
  readingOf({ kind: "support", outcome: null }, simulation, results);

function outcomeReading(simulation: Simulation, results: Results | null, outcomeId: string): Reading | Missing {
  const decision = results?.decisions.find((one) => one.outcomeId === outcomeId);
  if (!results || !decision) return { missing: reasonFor("decisions", simulation, results) };
  return readDecision(decision, simulation.status === "running");
}

/** One result: its question over it, or beside it when there are many. */
function Output(props: { prompt: string; reading: Reading | Missing; stacked: boolean; unusable: boolean }) {
  const shown = () => {
    const { reading } = props;
    return isMissing(reading) ? null : reading;
  };
  const missing = () => {
    const { reading } = props;
    return isMissing(reading) ? reading.missing : "";
  };
  // That these are only the first answers comes first, as the end may be cut.
  const words = ({ firstOnly, unit, meaning }: Reading) => [firstOnly ? "first answers" : "", unit, meaning].filter(Boolean).join(" · ");
  const answer = () => (
    <View class="min-w-0 gap-0.5" style={props.stacked ? {} : { flexGrow: 3, flexBasis: 0 }}>
      <If when={shown()} else={<Cut stop class="text-sm text-muted-foreground">{missing()}</Cut>}>
        {(reading) => (
          <>
            <View class="flex-row items-baseline gap-1.5">
              <Text class="shrink-0 text-sm font-semibold tabular-nums text-foreground">{reading().figure}</Text>
              <Cut stop class="min-w-0 flex-1 text-sm tabular-nums text-foreground">{words(reading())}</Cut>
            </View>
            {/* Over a result that must not be used it is said once, for all of them. */}
            <If when={!props.unusable}>
              <LeftOutLine responses={reading().responses} form="parts" />
            </If>
          </>
        )}
      </If>
    </View>
  );
  return (
    <If
      when={props.stacked}
      else={
        <View class="flex-row items-baseline gap-3">
          <Cut stop class={`${captionText} min-w-0 text-muted-foreground`} grow={2}>{props.prompt}</Cut>
          {answer()}
        </View>
      }
    >
      <View class="gap-px">
        <Cut stop class={`${captionText} text-muted-foreground`}>{props.prompt}</Cut>
        {answer()}
      </View>
    </If>
  );
}

/** More than this many outcomes are read on the Overview, so that the graph keeps its room. */
const SHOWN_OUTCOMES = 5;
/** With no more than this, each question has a line of its own and the band is still no higher than its inputs. */
const STACKED_OUTCOMES = 3;

function Outputs(props: { simulation: Simulation; results: Results | null; unusable: boolean }) {
  const outcomes = () => props.simulation.config.outcomes;
  const rest = () => outcomes().length - SHOWN_OUTCOMES;
  const stacked = () => outcomes().length <= STACKED_OUTCOMES;
  return (
    <View class="gap-1.5" testID="outputs">
      <Output prompt="Support for the statement" reading={supportReading(props.simulation, props.results)} stacked={stacked()} unusable={props.unusable} />
      <Each of={outcomes().slice(0, SHOWN_OUTCOMES)} key={(outcome) => outcome.id}>
        {(outcome) => <Output prompt={outcome().prompt} reading={outcomeReading(props.simulation, props.results, outcome().id)} stacked={stacked()} unusable={props.unusable} />}
      </Each>
      <If when={rest() > 0}>
        <View class="items-start">
          <Button
            look="quiet"
            flush="start"
            label={`Show ${counted(rest(), "more outcome", "more outcomes")} on the Overview`}
            onPress={() => setTab("overview")}
          />
        </View>
      </If>
    </View>
  );
}

function Title(props: { children: string; note?: string | null }) {
  return (
    <View class="min-w-0 flex-row items-baseline gap-2">
      <Text role="header" class="text-base font-semibold text-foreground">
        {props.children}
      </Text>
      <If when={props.note}>
        {(note) => <Text class={`${captionText} tabular-nums text-muted-foreground`}>{note()}</Text>}
      </If>
    </View>
  );
}

/** What the simulation was asked, and what came of it, over the graph of how. */
export function InputsOutputs(props: {
  simulation: Simulation;
  results: Results | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  /** Why the result must not be used, over it. */
  const unusable = () => props.results?.reliability.warnings.find((warning) => warning.unusable)?.message ?? null;
  const shortOutput = () => {
    const support = supportReading(props.simulation, props.results);
    if (isMissing(support)) return support.missing;
    const missing = hasLeftOut(support.responses) ? `, ${leftOut(support.responses)} left out` : "";
    return `Support ${support.figure}, ${support.meaning}${missing}`;
  };
  const column = (grow: number): { flexGrow: number; flexBasis: number } => ({ flexGrow: grow, flexBasis: 0 });
  return (
    <View role="region" accessibilityLabel="Inputs and outputs" class="border-b border-border">
      <If
        when={props.open}
        else={
          <View class="flex-row items-center" style={{ minHeight: grown(40) }}>
            <View class="min-w-0 flex-1 flex-row items-baseline gap-3 py-2 pl-6 pr-4">
              <Title>Inputs</Title>
              <Cut stop class="min-w-0 flex-1 text-sm text-muted-foreground">{props.simulation.config.question}</Cut>
            </View>
            <View class="min-w-0 flex-1 flex-row items-center gap-3 border-l border-border py-1.5 pl-6 pr-14">
              <Title>Outputs</Title>
              <If when={unusable()} else={<Cut stop class="min-w-0 flex-1 text-sm tabular-nums text-muted-foreground">{shortOutput()}</Cut>}>
                {(why) => <View class="min-w-0 flex-1"><Caution>{why()}</Caution></View>}
              </If>
            </View>
          </View>
        }
      >
        <View class="flex-row" testID="inputs-outputs">
          <View class="min-w-0 gap-2 pb-3 pl-6 pr-6 pt-2.5" style={column(50)}>
            <View class="flex-row items-center justify-between" style={{ minHeight: controlHeight() }}>
              <Title>Inputs</Title>
              <Button
                label="Show all"
                look="quiet"
                flush="end"
                testID="show-setup"
                onPress={() => {
                  askFor("page", props.simulation.id);
                  openSetup(props.simulation.id);
                }}
              />
            </View>
            <Inputs simulation={props.simulation} />
          </View>
          <View class="min-w-0 gap-2 border-l border-border pb-3 pl-6 pr-4 pt-2.5" style={column(50)}>
            <View class="flex-row items-center pr-10" style={{ minHeight: controlHeight() }}>
              <Title note={asOf(props.simulation, props.results)}>Outputs</Title>
            </View>
            <If when={unusable()}>{(why) => <Caution lines={3}>{why()}</Caution>}</If>
            <Outputs simulation={props.simulation} results={props.results} unusable={unusable() !== null} />
          </View>
        </View>
      </If>
      {/* One button for both, which keeps the focus as it opens and closes them. */}
      <View class={`absolute right-4 ${props.open ? "top-2.5" : "top-1.5"}`}>
        <IconButton
          icon={props.open ? ChevronUp : ChevronDown}
          label={props.open ? "Collapse inputs and outputs" : "Expand inputs and outputs"}
          testID="toggle-inputs"
          onPress={() => props.onOpenChange(!props.open)}
        />
      </View>
    </View>
  );
}
