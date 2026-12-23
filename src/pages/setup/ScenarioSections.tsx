/** The first parts of the form: where the simulation goes, what it asks, and the conditions it runs under. */
import { View } from "nsh";
import { Plus, StickyNote } from "nsh-icon-lucide";
import { spaces } from "../../state/library";
import { Button, IconButton, Input, Select } from "../../ui";
import { errorKey, LIMITS, nameFrom, newFactor, type FactorRow } from "./form";
import { Anchor, ColumnLabel, RemoveButton, Section } from "./parts";
import type { Setup } from "./setup";

/** The last choice of the space select. No space has it as its id. */
const NEW_SPACE = "new-space";
/** Two inputs side by side. A third takes a row of its own. */
const half = "min-w-[280px] flex-1";

export function BasicsSection(props: { setup: Setup }) {
  const { setup } = props;
  const naming = () => setup.newSpace() !== null;
  return (
    <Section title="Basics">
      <View class="flex-row flex-wrap items-start gap-x-3 gap-y-4">
        <If when={spaces().length > 0}>
          <View ref={setup.anchor("space")} class={half}>
            <Select
              label="Space"
              testID="setup-space"
              placeholder="Choose a space"
              hint={naming() ? undefined : "Keeps related simulations together."}
              error={naming() ? undefined : setup.error("space")}
              options={[
                ...spaces().map((space) => ({ value: space.id, label: space.name })),
                { value: NEW_SPACE, label: "New space…" },
              ]}
              value={naming() ? NEW_SPACE : setup.space()}
              onChange={(value) => setup.chooseSpace(value === NEW_SPACE ? { newName: "" } : { id: value })}
            />
          </View>
        </If>
        <If when={naming()}>
          <View ref={setup.anchor("space")} class={half}>
            <Input
              label={spaces().length > 0 ? "Name of the new space" : "Space"}
              testID="setup-new-space"
              placeholder="Membership"
              hint="Keeps related simulations together."
              error={setup.error("space")}
              value={setup.newSpace() ?? ""}
              onChange={(newName) => setup.chooseSpace({ newName })}
              autoFocus={spaces().length > 0}
            />
          </View>
        </If>
        <View ref={setup.anchor("name")} class={half}>
          <Input
            label="Name"
            testID="setup-name"
            placeholder={setup.form().question.trim() ? nameFrom(setup.form().question) : "Fee rise to $55"}
            hint="Left empty, it is named after the question."
            error={setup.error("name")}
            value={setup.name()}
            onChange={setup.rename}
          />
        </View>
      </View>
    </Section>
  );
}

export function QuestionSection(props: { setup: Setup }) {
  const { setup } = props;
  return (
    <Section title="Question" help="What the simulated people are asked, and what they know beforehand.">
      <Anchor at={setup.anchor("question")}>
        <Input
          label="What do you want to find out?"
          testID="setup-question"
          lines={3}
          placeholder="How will members react if the co-op raises its annual fee from $40 to $55?"
          error={setup.error("question")}
          value={setup.form().question}
          onChange={(question) => setup.patch({ question })}
        />
      </Anchor>
      <Anchor at={setup.anchor("context")}>
        <Input
          label="Background (optional)"
          testID="setup-context"
          lines={5}
          placeholder="The co-op has 2,300 members. The fee has been $40 since 2016. Rent for the shop went up 18% this year."
          hint="Facts everyone in the simulation knows. You can paste an announcement or an article."
          error={setup.error("context")}
          value={setup.form().context}
          onChange={(context) => setup.patch({ context })}
        />
      </Anchor>
    </Section>
  );
}

const examples = [
  { name: "Annual fee", value: "$55, up from $40" },
  { name: "Start date", value: "1 March" },
  { name: "Discount", value: "Half price for students" },
];

function Factor(props: { setup: Setup; factor: FactorRow; index: number }) {
  const { setup } = props;
  const { id } = props.factor;
  const called = () => props.factor.name.trim() || `factor ${props.index + 1}`;
  const example = () => examples[props.index % examples.length]!;
  const problem = (input: string) => setup.error(errorKey("factors", id, input));
  return (
    <Anchor at={setup.anchor(`factors.${id}`)}>
      <View class="gap-2">
        <View class="flex-row items-start gap-2">
          <View class="w-[190px]">
            <Input
              label={`Name of factor ${props.index + 1}`}
              hideLabel
              placeholder={example().name}
              error={problem("name")}
              value={props.factor.name}
              onChange={(name) => setup.editRow("factors", id, { name })}
              autoFocus={setup.isAdded(id)}
            />
          </View>
          <View class="min-w-0 flex-1">
            <Input
              label={`Value of ${called()}`}
              hideLabel
              placeholder={example().value}
              error={problem("value")}
              value={props.factor.value}
              onChange={(value) => setup.editRow("factors", id, { value })}
            />
          </View>
          <View class="flex-row">
            <IconButton
              icon={StickyNote}
              label={props.factor.note === null ? `Add note to ${called()}` : `Remove note of ${called()}`}
              onPress={() => setup.editRow("factors", id, { note: props.factor.note === null ? "" : null })}
            />
            <RemoveButton label={`Remove ${called()}`} onPress={() => setup.removeRow("factors", id)} />
          </View>
        </View>
        <If when={props.factor.note !== null}>
          <View class="pr-16">
            <Input
              label={`Note on ${called()}`}
              hideLabel
              placeholder="Note, such as why it has this value"
              error={problem("note")}
              value={props.factor.note ?? ""}
              onChange={(note) => setup.editRow("factors", id, { note })}
            />
          </View>
        </If>
      </View>
    </Anchor>
  );
}

export function FactorsSection(props: { setup: Setup }) {
  const { setup } = props;
  const rows = () => setup.form().factors;
  return (
    <Section
      title="Factors"
      help="The conditions of this scenario. To test a change, duplicate the simulation and change one factor."
    >
      <If when={rows().length > 0}>
        <View class="gap-2">
          <View class="flex-row gap-2">
            <ColumnLabel label="Name" class="w-[190px]" />
            <ColumnLabel label="Value" class="flex-1" />
          </View>
          <Each of={rows()} key={(factor) => factor.id}>
            {(factor, index) => <Factor setup={setup} factor={factor()} index={index()} />}
          </Each>
        </View>
      </If>
      <Button
        label="Add factor"
        icon={Plus}
        disabled={rows().length >= LIMITS.factors}
        tooltip={rows().length >= LIMITS.factors ? `A simulation has at most ${LIMITS.factors} factors` : undefined}
        onPress={() => setup.addRow("factors", newFactor())}
      />
    </Section>
  );
}
