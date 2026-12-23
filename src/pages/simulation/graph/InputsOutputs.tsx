import { Scroll, signal, Text, View, type JSX } from "nsh";
import { ChevronDown, ChevronUp } from "nsh-icon-lucide";
import { Button as BaseButton } from "nsh/base";
import type { Decision, Outcome, Results, Simulation } from "../../../api/types";
import { IconButton } from "../../../ui";
import { focusRing } from "../../../ui/styles";
import { counted, people, plain, scaleRange, shareText } from "../../../viz/format";
import { Cut } from "../../../viz/Cut";

/** The model a run used, or the one it is set to use, and where it runs. */
function modelLine({ config, model, providerName, sample }: Simulation): string {
  const name = model || config.model || "No model chosen";
  const parts = [sample ? "Written by hand, no model was used" : providerName ? `${name} through ${providerName}` : name];
  parts.push(counted(config.rounds, "round", "rounds"));
  if (config.seed !== null && !sample) parts.push(`seed ${config.seed}`);
  return parts.join(" · ");
}

function populationLine({ config }: Simulation): string {
  const { size, segments } = config.population;
  if (segments.length < 2) return people(size);
  return `${people(size)} · ${segments.map((segment) => `${segment.name} ${Math.round(segment.share)}%`).join(", ")}`;
}

/** An outcome's result in one line, or `null` while there is none. */
export function outcomeLine(decision: Decision | undefined): string | null {
  if (!decision) return null;
  switch (decision.kind) {
    case "choice": {
      const top = decision.options
        .filter((option) => option.latest !== null && option.latest.count > 0)
        .sort((a, b) => b.latest!.count - a.latest!.count);
      if (top.length === 0) return null;
      const best = top.filter((option) => option.latest!.count === top[0].latest!.count);
      const names = best.map((option) => option.option).join(" and ");
      return `${best.length > 1 ? `Tied: ${names}` : names}, ${shareText(top[0].latest!)}${best.length > 1 ? " each" : ""}`;
    }
    case "scale":
      return decision.mean === null ? null : `Mean ${plain(decision.mean)}${decision.min < 0 ? ", scale" : ""} ${scaleRange(decision)}`;
    case "open":
      if (decision.answered === 0) return null;
      return decision.groups.length === 0
        ? counted(decision.answered, "answer", "answers")
        : `${counted(decision.answered, "answer", "answers")} in ${counted(decision.groups.length, "group", "groups")}`;
  }
}

function noResult(simulation: Simulation): string {
  if (simulation.status === "running" || simulation.status === "draft") return "Appears when the run finishes.";
  return "No final result: nobody answered this in a final poll.";
}

function Line(props: { label: string; children: JSX.Element }) {
  return (
    <View class="flex-row gap-3">
      <Text class="w-28 shrink-0 text-[12px] leading-4 text-muted-foreground">{props.label}</Text>
      <View class="min-w-0 flex-1 gap-0.5">{props.children}</View>
    </View>
  );
}

function Value(props: { children: string; clamp?: number }) {
  return (
    <Cut class="select-text text-sm text-foreground" lines={props.clamp ?? 0}>{props.children}</Cut>
  );
}

/** About how long three lines of the column are. Shorter text is shown whole, without a control. */
const LONG_BACKGROUND = 180;

function Background(props: { text: string }) {
  const whole = signal(false);
  const long = () => props.text.length > LONG_BACKGROUND;
  return (
    <>
      <Value clamp={whole() || !long() ? 0 : 3}>{props.text}</Value>
      <If when={long()}>
        <BaseButton
          onPress={() => whole.set(!whole())}
          class={`group min-h-6 justify-center self-start rounded-(--radius-tick) ${focusRing}`}
        >
          <Text class="text-[12px] font-medium leading-4 text-primary group-hover:underline">
            {whole() ? "Show less" : "Show all"}
          </Text>
        </BaseButton>
      </If>
    </>
  );
}

function Inputs(props: { simulation: Simulation }) {
  const config = () => props.simulation.config;
  const events = () => [...config().events].sort((a, b) => a.round - b.round);
  return (
    <View class="gap-2.5">
      <Line label="Question">
        <Value>{config().question}</Value>
      </Line>
      <If when={config().context !== ""}>
        <Line label="Background">
          <Background text={config().context} />
        </Line>
      </If>
      <If when={config().factors.length > 0}>
        <Line label="Factors">
          <Each of={config().factors} key={(factor) => factor.id}>
            {(factor) => (
              <Text class="select-text text-sm text-foreground">
                {`${factor().name}: ${factor().value}`}
                <If when={!!factor().note}>
                  <Text class="text-subtle-foreground">{`  ${factor().note}`}</Text>
                </If>
              </Text>
            )}
          </Each>
        </Line>
      </If>
      <Line label="Population">
        <Value>{populationLine(props.simulation)}</Value>
      </Line>
      <If when={events().length > 0}>
        <Line label="Events">
          <Each of={events()} key={(event) => event.id}>
            {(event) => <Value>{`Round ${event().round}: ${event().content}`}</Value>}
          </Each>
        </Line>
      </If>
      <Line label="Model">
        <Value>{modelLine(props.simulation)}</Value>
      </Line>
    </View>
  );
}

function Output(props: { prompt: string; result: string | null; pending: string }) {
  return (
    <View class="gap-0.5">
      <Text class="text-[12px] leading-4 text-muted-foreground">{props.prompt}</Text>
      <Text class={`select-text text-sm tabular-nums ${props.result === null ? "text-subtle-foreground" : "font-medium text-foreground"}`}>
        {props.result ?? props.pending}
      </Text>
    </View>
  );
}

/** Support, said to be provisional while the run goes on. */
function supportLine(simulation: Simulation, results: Results | null): string | null {
  if (results === null) return null;
  const text = shareText(results.support.latest.support);
  return simulation.status === "running" ? `${text} so far` : text;
}

function Outputs(props: { simulation: Simulation; results: Results | null }) {
  const outcomes = (): Outcome[] => props.simulation.config.outcomes;
  const decision = (outcome: Outcome) => props.results?.decisions.find((one) => one.outcomeId === outcome.id);
  return (
    <View class="gap-2.5">
      <Output
        prompt="Support for the statement"
        result={supportLine(props.simulation, props.results)}
        pending={
          props.simulation.status === "failed" || props.simulation.status === "cancelled"
            ? "The run ended before the first answers."
            : "Appears with the first answers."
        }
      />
      <Each of={outcomes()} key={(outcome) => outcome.id}>
        {(outcome) => (
          <Output
            prompt={outcome().prompt}
            result={outcomeLine(decision(outcome()))}
            pending={noResult(props.simulation)}
          />
        )}
      </Each>
      <If when={outcomes().length === 0}>
        <Text class="text-sm leading-[18px] text-muted-foreground">
          No outcomes were defined. Support for the statement is measured in every simulation.
        </Text>
      </If>
    </View>
  );
}

function Title(props: { children: JSX.Element }) {
  return (
    <Text role="header" class="text-base font-semibold text-foreground">
      {props.children}
    </Text>
  );
}

/** What the simulation was asked, and what came of it, over the graph of how. */
export function InputsOutputs(props: {
  simulation: Simulation;
  results: Results | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  maxHeight: number;
}) {
  const shortOutput = () => {
    const support = supportLine(props.simulation, props.results);
    return support === null ? "No results yet" : `Support ${support}`;
  };
  const toggle = () => (
    <IconButton
      icon={props.open ? ChevronUp : ChevronDown}
      label={props.open ? "Collapse inputs and outputs" : "Expand inputs and outputs"}
      testID="toggle-inputs"
      onPress={() => props.onOpenChange(!props.open)}
    />
  );
  return (
    <View role="region" accessibilityLabel="Inputs and outputs" class="border-b border-border">
      <If
        when={props.open}
        else={
          <View class="flex-row items-center">
            <View class="min-w-0 flex-1 flex-row items-baseline gap-3 py-2 pl-6 pr-4">
              <Title>Inputs</Title>
              <Cut class="min-w-0 flex-1 text-sm text-muted-foreground">{props.simulation.config.question}</Cut>
            </View>
            <View class="min-w-0 flex-1 flex-row items-center gap-3 border-l border-border py-1.5 pl-6 pr-4">
              <Title>Outputs</Title>
              <Cut class="min-w-0 flex-1 text-sm tabular-nums text-muted-foreground">{shortOutput()}</Cut>
              {toggle()}
            </View>
          </View>
        }
      >
        <Scroll style={{ maxHeight: props.maxHeight }} testID="inputs-outputs">
          <View class="flex-row">
            <View class="min-w-0 gap-3 py-4 pl-6 pr-6" style={{ flexGrow: 58, flexBasis: 0 }}>
              <Title>Inputs</Title>
              <Inputs simulation={props.simulation} />
            </View>
            <View class="min-w-0 gap-3 border-l border-border py-4 pl-6 pr-4" style={{ flexGrow: 42, flexBasis: 0 }}>
              <View class="h-5 flex-row items-center justify-between">
                <Title>Outputs</Title>
                {toggle()}
              </View>
              <Outputs simulation={props.simulation} results={props.results} />
            </View>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
