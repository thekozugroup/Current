import { View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import type { OutcomeKind } from "../../api/types";
import { Button, FieldLabel, FieldMessage, Input, NumberField, SegmentedControl, type Option } from "../../ui";
import { errorKey, LIMITS, newOption, newOutcome, type OptionRow, type OutcomeRow } from "./form";
import { Anchor, RemoveButton, Section } from "./parts";
import type { Setup } from "./setup";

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

function Options(props: { setup: Setup; outcome: OutcomeRow }) {
  const { setup } = props;
  const { id } = props.outcome;
  let added = "";
  const change = (options: OptionRow[]) => setup.editRow("outcomes", id, { options });
  const add = () => {
    const option = newOption();
    added = option.id;
    change([...props.outcome.options, option]);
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
                  label={`Option ${index() + 1}`}
                  hideLabel
                  placeholder={optionExamples[index()] ?? "Another option"}
                  value={option().text}
                  onChange={(text) =>
                    change(props.outcome.options.map((one) => (one.id === option().id ? { ...one, text } : one)))
                  }
                  autoFocus={option().id === added}
                />
              </View>
              <View class="w-7">
                <If when={props.outcome.options.length > 2}>
                  <RemoveButton
                    label={`Remove option ${index() + 1}`}
                    onPress={() => change(props.outcome.options.filter((one) => one.id !== option().id))}
                  />
                </If>
              </View>
            </View>
          )}
        </Each>
      </View>
      <FieldMessage error={setup.error(errorKey("outcomes", id, "options"))} />
      <If when={props.outcome.options.length < LIMITS.options}>
        <View class="pt-0.5">
          <Button label="Add option" look="quiet" icon={Plus} onPress={add} />
        </View>
      </If>
    </View>
  );
}

function ScaleEnd(props: { setup: Setup; outcome: OutcomeRow; end: "min" | "max" }) {
  const { setup, end } = props;
  const { id } = props.outcome;
  const low = end === "min";
  const value = low ? "scaleMin" : "scaleMax";
  const label = low ? "minLabel" : "maxLabel";
  return (
    <View class="flex-row items-end gap-2">
      <View class="w-[92px]">
        <NumberField
          plain
          width={92}
          label={low ? "Lowest" : "Highest"}
          value={props.outcome[value]}
          onChange={(next) => setup.editRow("outcomes", id, { [value]: next })}
        />
      </View>
      <View class="min-w-0 flex-1">
        <Input
          label={low ? "What the lowest means (optional)" : "What the highest means (optional)"}
          placeholder={low ? "Not at all likely" : "Extremely likely"}
          error={setup.error(errorKey("outcomes", id, label))}
          value={props.outcome[label]}
          onChange={(next) => setup.editRow("outcomes", id, { [label]: next })}
        />
      </View>
    </View>
  );
}

function Outcome(props: { setup: Setup; outcome: OutcomeRow; index: number }) {
  const { setup } = props;
  const { id } = props.outcome;
  return (
    <Anchor at={setup.anchor(`outcomes.${id}`)}>
      <View class={`gap-3 ${props.index > 0 ? "border-t border-border pt-4" : ""}`}>
        <View class="flex-row items-center justify-between">
          <SegmentedControl
            label={`How outcome ${props.index + 1} is answered`}
            options={kinds}
            value={props.outcome.kind}
            onChange={(kind) => setup.editRow("outcomes", id, { kind })}
          />
          <RemoveButton label={`Remove outcome ${props.index + 1}`} onPress={() => setup.removeRow("outcomes", id)} />
        </View>
        <Input
          label="Question"
          lines={2}
          placeholder={examples[props.outcome.kind]}
          error={setup.error(errorKey("outcomes", id, "prompt"))}
          value={props.outcome.prompt}
          onChange={(prompt) => setup.editRow("outcomes", id, { prompt })}
          autoFocus={setup.isAdded(id)}
        />
        <If when={props.outcome.kind === "choice"}>
          <Options setup={setup} outcome={props.outcome} />
        </If>
        <If when={props.outcome.kind === "scale"}>
          <View class="gap-3">
            <ScaleEnd setup={setup} outcome={props.outcome} end="min" />
            <ScaleEnd setup={setup} outcome={props.outcome} end="max" />
            <FieldMessage error={setup.error(errorKey("outcomes", id, "scaleMax"))} />
          </View>
        </If>
      </View>
    </Anchor>
  );
}

export function OutcomesSection(props: { setup: Setup }) {
  const { setup } = props;
  const rows = () => setup.form().outcomes;
  const full = () => rows().length >= LIMITS.outcomes;
  return (
    <Section title="Outcomes" help="What to measure besides support, which every simulation measures. You can leave this empty.">
      <Each of={rows()} key={(outcome) => outcome.id}>
        {(outcome, index) => <Outcome setup={setup} outcome={outcome()} index={index()} />}
      </Each>
      <Button
        label="Add outcome"
        icon={Plus}
        disabled={full()}
        tooltip={full() ? `A simulation has at most ${LIMITS.outcomes} outcomes` : undefined}
        onPress={() => setup.addRow("outcomes", newOutcome())}
      />
    </Section>
  );
}
