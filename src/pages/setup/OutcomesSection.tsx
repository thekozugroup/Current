import { Text, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { LIMITS } from "../../api/limits";
import type { OutcomeKind } from "../../api/types";
import { Button, FieldLabel, FieldMessage, type Focusable, grown, Input, NumberField, SegmentedControl, type Option } from "../../ui";
import { addKey, errorKey, newOption, newOutcome, type OptionRow, type OutcomeRow } from "./form";
import { Anchor, RemoveButton, RemovedNotice, Section } from "./parts";
import type { Uses } from "./setup";

const kinds: Option<OutcomeKind>[] = [
  { value: "choice", label: "Choice" },
  { value: "scale", label: "Scale" },
  { value: "open", label: "Open text" },
];

const examples: Record<OutcomeKind, string> = {
  choice: "What will you do when your membership is up for renewal?",
  scale: "How likely are you to recommend the co-op to a friend?",
  open: "What would make the new fee feel fair to you?",
};
const optionExamples = ["Renew", "Wait and see", "Cancel"];

function Options(props: { setup: Uses<"edits" | "problems">; outcome: OutcomeRow; called: string }) {
  const { setup } = props;
  const { id } = props.outcome;
  let added = "";
  const fields = new Map<string, Focusable>();
  const change = (options: OptionRow[]) => setup.edits.editRow("outcomes", id, { options });
  const add = () => {
    const option = newOption();
    added = option.id;
    change([...props.outcome.options, option]);
  };
  /** Takes an option out and leaves the keyboard focus on the one in its place. */
  const remove = (at: number) => {
    const rest = props.outcome.options.filter((_, index) => index !== at);
    change(rest);
    const next = rest[Math.min(at, rest.length - 1)];
    if (next) setTimeout(() => fields.get(next.id)?.focus(), 0);
  };
  return (
    <View class="gap-1.5">
      <FieldLabel label="Options" />
      <View class="gap-2">
        <Each of={props.outcome.options} key={(option) => option.id}>
          {(option, index) => (
            <View class="flex-row items-start gap-2">
              <View class="min-w-0 flex-1">
                <Input
                  label={`Option ${index() + 1} of ${props.called}`}
                  hideLabel
                  placeholder={optionExamples[index()] ?? "Another option"}
                  value={option().text}
                  onChange={(text) =>
                    change(props.outcome.options.map((one) => (one.id === option().id ? { ...one, text } : one)))
                  }
                  ref={(field) => {
                    fields.set(option().id, field);
                    if (index() === 0) setup.problems.input(errorKey("outcomes", id, "options"))(field);
                  }}
                  autoFocus={option().id === added}
                />
              </View>
              <View style={{ width: grown(28) }}>
                <If when={props.outcome.options.length > 2}>
                  <RemoveButton
                    label={`Remove option ${index() + 1} of ${props.called}`}
                    onPress={() => remove(index())}
                  />
                </If>
              </View>
            </View>
          )}
        </Each>
      </View>
      <FieldMessage error={setup.problems.error(errorKey("outcomes", id, "options"))} />
      <If when={props.outcome.options.length < LIMITS.options}>
        <View class="flex-row pt-0.5">
          <Button label="Add option" spokenLabel={`Add option to ${props.called}`} look="quiet" flush="start" icon={Plus} onPress={add} />
        </View>
      </If>
    </View>
  );
}

function ScaleEnd(props: { setup: Uses<"edits" | "problems">; outcome: OutcomeRow; called: string; end: "min" | "max" }) {
  const { setup, end } = props;
  const { id } = props.outcome;
  const low = end === "min";
  const value = low ? "scaleMin" : "scaleMax";
  const label = low ? "minLabel" : "maxLabel";
  const heading = low ? "Lowest" : "Highest";
  const meaning = low ? "What the lowest means" : "What the highest means";
  return (
    <View class="flex-row items-start gap-2">
      <View class="gap-1.5">
        <FieldLabel label={heading} />
        <NumberField
          plain
          hideLabel
          width={92}
          label={`${heading} of ${props.called}`}
          ref={setup.problems.input(errorKey("outcomes", id, value))}
          marked={!!setup.problems.error(errorKey("outcomes", id, value))}
          spokenHint={setup.problems.error(errorKey("outcomes", id, value))}
          value={props.outcome[value]}
          onChange={(next) => setup.edits.editRow("outcomes", id, { [value]: next })}
        />
      </View>
      <View class="min-w-0 flex-1">
        <Input
          label={`${meaning} (optional)`}
          spokenLabel={`${meaning} in ${props.called} (optional)`}
          placeholder={low ? "Not at all likely" : "Extremely likely"}
          ref={setup.problems.input(errorKey("outcomes", id, label))}
          error={setup.problems.error(errorKey("outcomes", id, label))}
          value={props.outcome[label]}
          onChange={(next) => setup.edits.editRow("outcomes", id, { [label]: next })}
        />
      </View>
    </View>
  );
}

function Outcome(props: { setup: Uses<"edits" | "problems">; outcome: OutcomeRow; index: number }) {
  const { setup } = props;
  const { id } = props.outcome;
  const called = () => `outcome ${props.index + 1}`;
  return (
    <Anchor at={setup.problems.anchor(`outcomes.${id}`)}>
      <View role="group" accessibilityLabel={`Outcome ${props.index + 1}`} class="gap-3 border-t border-border pt-3">
        <View class="flex-row items-center justify-between" style={{ height: grown(28) }}>
          <Text role="header" class="text-sm font-medium text-foreground">{`Outcome ${props.index + 1}`}</Text>
          <RemoveButton
            label={`Remove ${called()}`}
            onPress={() => setup.edits.removeRow("outcomes", id, `Outcome ${props.index + 1}`)}
          />
        </View>
        <View class="gap-1.5">
          <FieldLabel label="Answer type" />
          <SegmentedControl
            label={`Answer type of ${called()}`}
            options={kinds}
            value={props.outcome.kind}
            onChange={(kind) => setup.edits.editRow("outcomes", id, { kind })}
          />
        </View>
        <Input
          label="Question to ask"
          spokenLabel={`Question to ask in ${called()}`}
          lines={2}
          placeholder={examples[props.outcome.kind]}
          ref={setup.problems.input(errorKey("outcomes", id, "prompt"))}
          error={setup.problems.error(errorKey("outcomes", id, "prompt"))}
          value={props.outcome.prompt}
          onChange={(prompt) => setup.edits.editRow("outcomes", id, { prompt })}
          autoFocus={setup.edits.isAdded(id)}
        />
        <If when={props.outcome.kind === "choice"}>
          <Options setup={setup} outcome={props.outcome} called={called()} />
        </If>
        <If when={props.outcome.kind === "scale"}>
          <View class="gap-3">
            <ScaleEnd setup={setup} outcome={props.outcome} called={called()} end="min" />
            <ScaleEnd setup={setup} outcome={props.outcome} called={called()} end="max" />
            <FieldMessage
              error={setup.problems.error(errorKey("outcomes", id, "scaleMin")) ?? setup.problems.error(errorKey("outcomes", id, "scaleMax"))}
            />
          </View>
        </If>
      </View>
    </Anchor>
  );
}

export function OutcomesSection(props: { setup: Uses<"draft" | "edits" | "problems"> }) {
  const { setup } = props;
  const rows = () => setup.draft.form().outcomes;
  const full = () => rows().length >= LIMITS.outcomes;
  return (
    <Section title="Outcomes" help="The questions that everyone in the simulation answers.">
      <Anchor at={setup.problems.anchor("proposition")}>
        <Input
          label="Statement (optional)"
          testID="setup-statement"
          lines={2}
          placeholder="The new membership fee is acceptable."
          hint="People support or oppose this. If empty, Current writes it."
          ref={setup.problems.input("proposition")}
          error={setup.problems.error("proposition")}
          value={setup.draft.form().proposition}
          onChange={(proposition) => setup.edits.patch({ proposition })}
        />
      </Anchor>
      <Each of={rows()} key={(outcome) => outcome.id}>
        {(outcome, index) => (
          <>
            <RemovedNotice setup={setup} list="outcomes" at={index()} />
            <Outcome setup={setup} outcome={outcome()} index={index()} />
          </>
        )}
      </Each>
      <RemovedNotice setup={setup} list="outcomes" at={rows().length} />
      <View class="flex-row">
        <Button
          ref={setup.problems.input(addKey("outcomes"))}
          label="Add outcome"
          icon={Plus}
          disabled={full()}
          tooltip={full() ? `At most ${LIMITS.outcomes} outcomes` : undefined}
          onPress={() => setup.edits.addRow("outcomes", newOutcome())}
        />
      </View>
    </Section>
  );
}
