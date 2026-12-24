import { Text, untracked, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { LIMITS } from "../../api/limits";
import { besideEdit } from "../../endpoints/testing";
import { Button, captionText, controlHeight, exactPercent, FieldLabel, grown, Input, Notice, NumberField, people } from "../../ui";
import { addKey, errorKey, isSplitEvenly, newSegment, shareTotal, splitEvenly, type SegmentRow } from "./form";
import { Anchor, ColumnLabel, exampleAt, RemoveButton, RemovedNotice, Section } from "./parts";
import type { Uses } from "./setup";
import { UNDO_SUGGESTIONS } from "./suggestions";

const examples = [
  { name: "Long-time members", description: "Joined more than five years ago and shop there every week." },
  { name: "New members", description: "Joined in the last year, mostly for the vegetable box." },
  { name: "Staff", description: "Work in the shop and hear complaints first." },
] as const;

function Segment(props: { setup: Uses<"edits" | "problems" | "estimate">; segment: SegmentRow; index: number }) {
  const { setup } = props;
  const { id } = props.segment;
  const called = () => props.segment.name.trim() || `segment ${props.index + 1}`;
  const example = () => exampleAt(examples, props.index);
  const key = (input: string) => errorKey("segments", id, input);
  const size = () => {
    const found = setup.estimate.now()?.segments.find((one) => one.segmentId === id);
    return found ? people(found.size) : "";
  };
  return (
    <Anchor at={setup.problems.anchor(`segments.${id}`)}>
      <View class="gap-2">
        <View class="flex-row items-start gap-2">
          <View class="min-w-0 flex-1">
            <Input
              label={`Name of segment ${props.index + 1}`}
              hideLabel
              placeholder={example().name}
              ref={setup.problems.input(key("name"))}
              error={setup.problems.error(key("name"))}
              value={props.segment.name}
              onChange={(name) => setup.edits.editRow("segments", id, { name })}
              autoFocus={setup.edits.isAdded(id)}
            />
          </View>
          <NumberField
            plain
            hideLabel
            label={`Share of ${called()} in percent`}
            unit="%"
            width={68}
            {...LIMITS.share}
            ref={(field) => {
              setup.problems.input(key("share"))(field);
              // A wrong total is put right at any share. The first one is as good as another.
              if (untracked(() => props.index) === 0) setup.problems.input("shares")(field);
            }}
            error={setup.problems.error(key("share"))}
            value={props.segment.share}
            onChange={(share) => setup.edits.editRow("segments", id, { share })}
          />
          <View class="justify-center" style={{ height: controlHeight(), width: grown(72) }}>
            <Text class="text-right text-sm tabular-nums text-subtle-foreground">
              {size()}
            </Text>
          </View>
          <RemoveButton label={`Remove ${called()}`} onPress={() => setup.edits.removeRow("segments", id, `Segment ${props.index + 1}`)} />
        </View>
        <View style={{ paddingRight: 8 + controlHeight() }}>
          <Input
            label="Description"
            spokenLabel={`Description of ${called()}`}
            lines={2}
            placeholder={example().description}
            ref={setup.problems.input(key("description"))}
            error={setup.problems.error(key("description"))}
            value={props.segment.description}
            onChange={(description) => setup.edits.editRow("segments", id, { description })}
          />
        </View>
      </View>
    </Anchor>
  );
}

export function PeopleSection(props: { setup: Uses<"draft" | "edits" | "problems" | "estimate" | "suggestions"> }) {
  const { setup } = props;
  const rows = () => setup.draft.form().segments;
  const total = () => shareTotal(rows()) ?? 100;
  const wrongTotal = () => Math.abs(total() - 100) >= 0.5;
  const uneven = () => rows().length > 1 && !isSplitEvenly(rows());
  const full = () => rows().length >= LIMITS.segments;
  return (
    <Section title="People" help="Each person gets a name, a background and habits.">
      <Anchor at={setup.problems.anchor("size")}>
        <NumberField
          label="Number of people"
          testID="setup-size"
          ref={setup.problems.input("size")}
          {...LIMITS.people}
          hint="More people give steadier numbers and take more model calls."
          error={setup.problems.error("size")}
          value={setup.draft.form().size}
          onChange={(size) => setup.edits.patch({ size })}
        />
      </Anchor>
      <View class="gap-3">
        <View class="gap-1">
          <FieldLabel label="Segments (optional)" />
          <Text class={`${captionText} text-subtle-foreground`}>
            Groups whose views may differ, such as staff and customers.
          </Text>
        </View>
        <If when={rows().length > 0}>
          <View class="gap-1.5">
            <View class="flex-row gap-2">
              <ColumnLabel label="Name" />
              <ColumnLabel label="Share" width={grown(68) + grown(72) + controlHeight() + 16} />
            </View>
            <View class="gap-4">
              <Each of={rows()} key={(segment) => segment.id}>
                {(segment, index) => (
                  <>
                    <RemovedNotice setup={setup} list="segments" at={index()} />
                    <Segment setup={setup} segment={segment()} index={index()} />
                  </>
                )}
              </Each>
            </View>
          </View>
        </If>
        <RemovedNotice setup={setup} list="segments" at={rows().length} />
        <If when={wrongTotal()}>
          <Anchor at={setup.problems.anchor("shares")}>
            <Notice
              live
              tone={setup.problems.error("shares") ? "danger" : "warning"}
              message={
                setup.problems.error("shares")
                  ? `${exactPercent(total() / 100)} in total. ${setup.problems.error("shares")}`
                  : `Shares add up to ${exactPercent(total() / 100)}. People are divided in proportion.`
              }
            />
          </Anchor>
        </If>
        <View class="gap-1.5">
          <View class="flex-row gap-2">
            <Button
              ref={setup.problems.input(addKey("segments"))}
              label="Add segment"
              icon={Plus}
              disabled={full()}
              tooltip={full() ? `At most ${LIMITS.segments} segments` : undefined}
              onPress={() => setup.edits.addRow("segments", newSegment())}
            />
            <Button
              label={setup.suggestions.busy() ? "Suggesting segments…" : "Suggest segments"}
              busy={setup.suggestions.busy()}
              tooltip="Asks your model for groups that fit the question"
              onPress={() => void setup.suggestions.ask()}
            />
            <If when={uneven()}>
              <Button
                label="Split evenly"
                onPress={() => {
                  setup.edits.patch({ segments: splitEvenly(rows()) });
                  const [first] = rows();
                  if (first) setup.problems.focus(errorKey("segments", first.id, "share"));
                }}
              />
            </If>
          </View>
          <If when={setup.suggestions.problem()}>
            {(problem) => (
              <Text accessibilityLiveRegion="polite" class={`${captionText} text-subtle-foreground`}>
                {problem()}
              </Text>
            )}
          </If>
        </View>
        <If when={setup.suggestions.error()}>
          {(failure) => <Notice live tone="danger" message={besideEdit(failure())} remoteText={failure().remoteText} />}
        </If>
        <If when={setup.suggestions.hasReplaced()}>
          <Notice live center tone="plain" message="Your segments were replaced.">
            <Button ref={setup.problems.input(UNDO_SUGGESTIONS)} label="Undo" onPress={setup.suggestions.undo} />
          </Notice>
        </If>
        <If when={setup.suggestions.hasOffered()}>
          <Notice live center tone="plain" message="The suggested segments are ready.">
            <Button label="Keep mine" onPress={() => setup.suggestions.settle("keep")} />
            <Button label="Use suggestions" onPress={() => setup.suggestions.settle("use")} />
          </Notice>
        </If>
      </View>
    </Section>
  );
}
