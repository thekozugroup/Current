import { Text, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { Button, FieldLabel, Input, NumberField, RoundTicks, Select } from "../../ui";
import { errorKey, LIMITS, newEvent, type EventRow } from "./form";
import { Anchor, ColumnLabel, RemoveButton, RemovedNotice, Section } from "./parts";
import type { Setup } from "./setup";

const examples = [
  "A nearby supermarket opens an organic section with lower prices.",
  "The board publishes the full budget and answers questions.",
];

function Event(props: { setup: Setup; event: EventRow; index: number }) {
  const { setup } = props;
  const { id } = props.event;
  const rounds = () => setup.form().rounds ?? 0;
  /** The rounds there are, and the event's own when there are fewer now. */
  const choices = () => {
    const all = Array.from({ length: rounds() }, (_, index) => index + 1);
    return props.event.round > rounds() ? [...all, props.event.round] : all;
  };
  const problem = () =>
    props.event.round > rounds()
      ? `There are only ${rounds()} rounds now.`
      : setup.error(errorKey("events", id, "round"));
  return (
    <Anchor at={setup.anchor(`events.${id}`)}>
      <View class="flex-row items-start gap-2">
        <View class="w-[116px]">
          <Select
            label={`Round of event ${props.index + 1}`}
            hideLabel
            placeholder="Round"
            options={choices().map((round) => ({ value: String(round), label: `Round ${round}` }))}
            value={String(props.event.round)}
            error={problem()}
            ref={setup.input(errorKey("events", id, "round"))}
            onChange={(round) => setup.editRow("events", id, { round: Number(round) })}
          />
        </View>
        <View class="min-w-0 flex-1">
          <Input
            label={`What happens in event ${props.index + 1}`}
            hideLabel
            lines={2}
            placeholder={examples[props.index % examples.length]}
            ref={setup.input(errorKey("events", id, "content"))}
            error={setup.error(errorKey("events", id, "content"))}
            value={props.event.content}
            onChange={(content) => setup.editRow("events", id, { content })}
            autoFocus={setup.isAdded(id)}
          />
        </View>
        <RemoveButton label={`Remove event ${props.index + 1}`} onPress={() => setup.removeRow("events", id, `Event ${props.index + 1}`)} />
      </View>
    </Anchor>
  );
}

export function DiscussionSection(props: { setup: Setup }) {
  const { setup } = props;
  const rows = () => setup.form().events;
  const rounds = () => setup.form().rounds ?? 0;
  const full = () => rows().length >= LIMITS.events;
  return (
    <Section title="Discussion" help="In each round people read what others wrote, then post, reply, react or stay quiet.">
      <Anchor at={setup.anchor("rounds")}>
        <NumberField
          label="Rounds"
          testID="setup-rounds"
          {...LIMITS.rounds}
          hint="From 0 to 20. With 0 rounds everyone answers once and there is no discussion."
          ref={setup.input("rounds")}
          error={setup.error("rounds")}
          value={setup.form().rounds}
          onChange={(next) => setup.patch({ rounds: next })}
          trailing={
            <View accessibilityElementsHidden class="pl-2">
              <RoundTicks size="page" progress={{ round: 0, totalRounds: Math.min(rounds(), LIMITS.rounds.max) }} />
            </View>
          }
        />
      </Anchor>
      <If
        when={rounds() > 0}
        else={
          <If when={rows().length > 0}>
            <Text class="text-sm text-subtle-foreground">Events are left out, as there are no rounds for them.</Text>
          </If>
        }
      >
        <View class="gap-3">
          <View class="gap-1">
            <FieldLabel label="Events (optional)" />
            <Text class="text-xs text-subtle-foreground">News that reaches everyone at the start of a round.</Text>
          </View>
          <If when={rows().length > 0}>
            <View class="gap-1.5">
              <View class="flex-row gap-2">
                <ColumnLabel label="Round" class="w-[116px]" />
                <ColumnLabel label="What happens" class="flex-1" />
              </View>
              <View class="gap-3">
                <Each of={rows()} key={(event) => event.id}>
                  {(event, index) => (
                    <>
                      <RemovedNotice setup={setup} list="events" at={index()} />
                      <Event setup={setup} event={event()} index={index()} />
                    </>
                  )}
                </Each>
              </View>
            </View>
          </If>
          <RemovedNotice setup={setup} list="events" at={rows().length} />
          <View class="flex-row">
            <Button
              label="Add event"
              icon={Plus}
              disabled={full()}
              tooltip={full() ? `A simulation has at most ${LIMITS.events} events` : undefined}
              onPress={() => setup.addRow("events", newEvent(Math.min(rows().at(-1)?.round ?? Math.ceil(rounds() / 2), rounds())))}
            />
          </View>
        </View>
      </If>
    </Section>
  );
}
