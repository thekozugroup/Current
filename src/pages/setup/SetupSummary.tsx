import { Text, View, type JSX } from "nsh";
import type { Outcome, Simulation } from "../../api/types";
import { duplicateAndOpen } from "../../state/simulation-actions";
import { Button, captionText, Column, exact, PageScroll, percent, RoundTicks, whole } from "../../ui";
import { Section } from "./parts";

function Entry(props: { label: string; children: JSX.Element }) {
  return (
    <View class="flex-row items-start gap-4">
      <Text class={`w-[132px] pt-0.5 text-muted-foreground ${captionText}`}>{props.label}</Text>
      <View class="min-w-0 flex-1 gap-1">{props.children}</View>
    </View>
  );
}

const Value = (props: { text: string; muted?: boolean }) => (
  <Text class={`select-text text-sm leading-5 ${props.muted ? "text-subtle-foreground" : "text-foreground"}`}>{props.text}</Text>
);

function answers(outcome: Outcome): string {
  if (outcome.kind === "choice") return `Choice: ${outcome.options.join(", ")}`;
  if (outcome.kind === "open") return "Open text";
  const end = (value: number | null, label: string | null) =>
    [value === null ? "" : exact(value), label ? `(${label})` : ""].filter(Boolean).join(" ");
  return `Scale from ${end(outcome.scaleMin, outcome.minLabel)} to ${end(outcome.scaleMax, outcome.maxLabel)}`;
}

/** The setup of a simulation that cannot be changed any more, to read and to copy from. */
export function SetupSummary(props: { simulation: Simulation }) {
  const { config } = props.simulation;
  const running = () => props.simulation.status === "running";
  const statement = props.simulation.proposition || config.proposition;
  const segments = config.population.segments;
  return (
    <View class="flex-1">
      <PageScroll>
        <Column class="gap-8 pb-8 pt-4">
          <Section title="Question">
            <Value text={config.question} />
            <If when={!!config.context}>
              <Entry label="Background">
                <Value text={config.context} />
              </Entry>
            </If>
            <If when={!!statement}>
              <Entry label="Statement measured">
                <Value text={statement} />
              </Entry>
            </If>
          </Section>
          <If when={config.factors.length > 0}>
            <Section title="Factors">
              <Each of={config.factors}>
                {(factor) => (
                  <Entry label={factor().name}>
                    <Value text={factor().value} />
                    <If when={!!factor().note}>
                      <Value muted text={factor().note ?? ""} />
                    </If>
                  </Entry>
                )}
              </Each>
            </Section>
          </If>
          <Section title="People">
            <Entry label="Number of people">
              <Value text={whole(config.population.size)} />
            </Entry>
            <Each of={segments}>
              {(segment) => (
                <Entry label={segment().name}>
                  <Value text={percent(segment().share / 100)} />
                  <If when={!!segment().description}>
                    <Value muted text={segment().description} />
                  </If>
                </Entry>
              )}
            </Each>
            <If when={segments.length === 0}>
              <Entry label="Segments">
                <Value text="None. A varied general population." />
              </Entry>
            </If>
          </Section>
          <If when={config.outcomes.length > 0}>
            <Section title="Outcomes">
              <Each of={config.outcomes}>
                {(outcome) => (
                  <View class="gap-1">
                    <Value text={outcome().prompt} />
                    <Value muted text={answers(outcome())} />
                  </View>
                )}
              </Each>
            </Section>
          </If>
          <Section title="Discussion">
            <Entry label="Rounds">
              <View class="h-5 flex-row items-center gap-3">
                <Value text={config.rounds === 0 ? "None. Everyone answered once." : whole(config.rounds)} />
                <If when={config.rounds > 0}>
                  <View accessibilityElementsHidden>
                    <RoundTicks size="page" progress={{ round: 0, totalRounds: config.rounds }} />
                  </View>
                </If>
              </View>
            </Entry>
            <Each of={config.events}>
              {(event) => (
                <Entry label={`Event in round ${event().round}`}>
                  <Value text={event().content} />
                </Entry>
              )}
            </Each>
          </Section>
          <Section title="Model">
            <Entry label="Endpoint">
              <Value text={props.simulation.providerName ?? (props.simulation.sample ? "None. The example was written by hand." : "Not recorded")} />
            </Entry>
            <If when={!!(props.simulation.model || config.model)}>
              <Entry label="Model">
                <Value text={props.simulation.model || config.model} />
              </Entry>
            </If>
            <Entry label="Asked twice">
              <Value text={config.stabilityCheck ? "Yes, to measure answer noise" : "No"} />
            </Entry>
            <Entry label="Active per round">
              <Value text={`${percent(config.activeShare)} of the people`} />
            </Entry>
            <Entry label="Temperature">
              <Value text={exact(config.temperature)} />
            </Entry>
            <Entry label="Requests at once">
              <Value text={whole(config.concurrency)} />
            </Entry>
            <If when={config.seed !== null}>
              <Entry label="Seed">
                <Value text={String(config.seed)} />
              </Entry>
            </If>
          </Section>
        </Column>
      </PageScroll>
      <View class="border-t border-border">
        <Column class="min-h-14 flex-row items-center gap-4 py-3">
          <Text class="min-w-0 flex-1 text-sm text-muted-foreground">
            {running()
              ? "The setup of a running simulation cannot be changed."
              : "This simulation has run, so its setup stays as it was. To change something, duplicate it."}
          </Text>
          <Button
            size="large"
            look="primary"
            label="Duplicate"
            onPress={() => void duplicateAndOpen(props.simulation.id)}
          />
        </Column>
      </View>
    </View>
  );
}
