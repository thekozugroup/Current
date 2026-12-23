import { Text, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { Button, FieldLabel, Input, Notice, NumberField } from "../../ui";
import { errorKey, LIMITS, newSegment, shareTotal, splitEvenly, type SegmentRow } from "./form";
import { Anchor, RemoveButton, Section } from "./parts";
import type { Setup } from "./setup";

const examples = [
  { name: "Long-time members", description: "Joined more than five years ago and shop there every week." },
  { name: "New members", description: "Joined in the last year, mostly for the vegetable box." },
  { name: "Staff", description: "Work in the shop and hear complaints first." },
];

function Segment(props: { setup: Setup; segment: SegmentRow; index: number }) {
  const { setup } = props;
  const { id } = props.segment;
  const called = () => props.segment.name.trim() || `segment ${props.index + 1}`;
  const example = () => examples[props.index % examples.length]!;
  const problem = (input: string) => setup.error(errorKey("segments", id, input));
  const people = () => setup.estimate()?.segments.find((one) => one.segmentId === id)?.size;
  return (
    <Anchor at={setup.anchor(`segments.${id}`)}>
      <View class="gap-2">
        <View class="flex-row items-start gap-2">
          <View class="min-w-0 flex-1">
            <Input
              label={`Name of segment ${props.index + 1}`}
              hideLabel
              placeholder={example().name}
              error={problem("name")}
              value={props.segment.name}
              onChange={(name) => setup.editRow("segments", id, { name })}
              autoFocus={setup.isAdded(id)}
            />
          </View>
          <NumberField
            plain
            hideLabel
            label={`Share of ${called()} in percent`}
            unit="%"
            width={68}
            min={0}
            max={100}
            error={problem("share")}
            value={props.segment.share}
            onChange={(share) => setup.editRow("segments", id, { share })}
          />
          <View class="h-7 w-[72px] justify-center">
            <Text class="text-right text-sm tabular-nums text-subtle-foreground">
              {people() === undefined ? "" : people() === 1 ? "1 person" : `${people()} people`}
            </Text>
          </View>
          <RemoveButton label={`Remove ${called()}`} onPress={() => setup.removeRow("segments", id)} />
        </View>
        <View class="pr-9">
          <Input
            label={`Description of ${called()}`}
            hideLabel
            lines={2}
            placeholder={example().description}
            error={problem("description")}
            value={props.segment.description}
            onChange={(description) => setup.editRow("segments", id, { description })}
          />
        </View>
      </View>
    </Anchor>
  );
}

export function PeopleSection(props: { setup: Setup }) {
  const { setup } = props;
  const rows = () => setup.form().segments;
  const total = () => shareTotal(rows());
  const wrongTotal = () => total() !== null && Math.abs(total()! - 100) >= 0.5;
  const full = () => rows().length >= LIMITS.segments;
  return (
    <Section title="People" help="Who takes part. Each person gets a name, a background and habits of their own.">
      <Anchor at={setup.anchor("size")}>
        <NumberField
          label="Number of people"
          testID="setup-size"
          {...LIMITS.people}
          hint="From 4 to 200. More people give steadier numbers and take more model calls."
          error={setup.error("size")}
          value={setup.form().size}
          onChange={(size) => setup.patch({ size })}
        />
      </Anchor>
      <View class="gap-4">
        <View class="gap-1">
          <FieldLabel label="Segments (optional)" />
          <Text class="text-xs text-subtle-foreground">
            Groups whose views may differ. Without segments, Current makes up a varied general population.
          </Text>
        </View>
        <Each of={rows()} key={(segment) => segment.id}>
          {(segment, index) => <Segment setup={setup} segment={segment()} index={index()} />}
        </Each>
        <Anchor at={setup.anchor("shares")}>
          <If when={rows().length > 0}>
            <View class="flex-row items-center gap-3 pr-9">
              <View class="min-w-0 flex-1">
                <If
                  when={wrongTotal()}
                  else={<Text class="text-sm text-subtle-foreground">Shares add up to 100%</Text>}
                >
                  <Notice
                    live
                    tone={setup.error("shares") ? "danger" : "warning"}
                    message={setup.error("shares") ? `${total()}% in total. ${setup.error("shares")}` : `Shares add up to ${total()}%`}
                  />
                </If>
              </View>
              <Button label="Split evenly" onPress={() => setup.patch({ segments: splitEvenly(rows()) })} />
            </View>
          </If>
        </Anchor>
        <View class="flex-row gap-2">
          <Button
            label="Add segment"
            icon={Plus}
            disabled={full()}
            tooltip={full() ? `A simulation has at most ${LIMITS.segments} segments` : undefined}
            onPress={() => setup.addRow("segments", newSegment())}
          />
          <Button
            label={setup.suggesting() ? "Suggesting segments…" : "Suggest segments"}
            busy={setup.suggesting()}
            disabled={setup.suggestBlocked() !== null}
            tooltip={setup.suggestBlocked() ?? "Asks your model for groups that fit the question"}
            onPress={() => void setup.suggestSegments()}
          />
        </View>
        <If when={setup.suggestError() !== null}>
          <Notice live tone="danger" message={setup.suggestError() ?? ""} />
        </If>
        <If when={setup.replaced() !== null}>
          <Notice live tone="plain" message="The suggested segments took the place of yours.">
            <Button
              label="Bring mine back"
              onPress={() => {
                const before = setup.replaced();
                if (before) setup.patch({ segments: before });
                setup.replaced.set(null);
              }}
            />
          </Notice>
        </If>
      </View>
    </Section>
  );
}
