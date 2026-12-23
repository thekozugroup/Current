/** The first parts of the form: where the simulation goes, what it asks, and the conditions it runs under. */
import { View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { spaces } from "../../state/library";
import { Button, Input, Select } from "../../ui";
import { errorKey, LIMITS, nameFrom, newFactor, type FactorRow } from "./form";
import { Anchor, ColumnLabel, RemoveButton, RemovedNotice, Section } from "./parts";
import type { Setup } from "./setup";

/** The last choice of the space select. No space has it as its id. */
const NEW_SPACE = "new-space";
/** What a space is for, which its name does not say to someone who cannot see the sidebar. */
const ABOUT_SPACES = "Keeps related simulations together.";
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
              ref={setup.input("space")}
              placeholder="Choose a space"
              spokenHint={ABOUT_SPACES}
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
              ref={setup.input("space")}
              placeholder="Membership"
              spokenHint={ABOUT_SPACES}
              error={setup.error("space")}
              value={setup.newSpace() ?? ""}
              onChange={(newName) => setup.chooseSpace({ newName })}
              autoFocus={spaces().length > 0}
            />
          </View>
        </If>
        <View ref={setup.anchor("name")} class={half}>
          <Input
            label="Name (optional)"
            testID="setup-name"
            ref={setup.input("name")}
            placeholder={setup.form().question.trim() ? nameFrom(setup.form().question) : "Fee rise to $55"}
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
    <Section title="Question">
      <Anchor at={setup.anchor("question")}>
        <Input
          label="What do you want to find out?"
          testID="setup-question"
          ref={setup.input("question")}
          lines={3}
          placeholder="How will members react if the co-op raises its annual fee from $40 to $55?"
          hint={setup.suggestHint("question")}
          error={setup.error("question")}
          value={setup.form().question}
          onChange={(question) => setup.patch({ question })}
        />
      </Anchor>
      <Anchor at={setup.anchor("context")}>
        <Input
          label="Background (optional)"
          testID="setup-context"
          ref={setup.input("context")}
          lines={5}
          placeholder="The co-op has 2,300 members. The fee has been $40 since 2016. Rent for the shop went up 18% this year."
          hint="Facts everyone in the simulation knows."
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
  /** A note asked for here takes the focus. One that came with the setup does not. */
  let noteAdded = false;
  const key = (input: string) => errorKey("factors", id, input);
  return (
    <Anchor at={setup.anchor(`factors.${id}`)}>
      <View class="flex-row items-start gap-2">
        <View class="w-[190px]">
          <Input
            label={`Name of factor ${props.index + 1}`}
            hideLabel
            placeholder={example().name}
            ref={setup.input(key("name"))}
            error={setup.error(key("name"))}
            value={props.factor.name}
            onChange={(name) => setup.editRow("factors", id, { name })}
            autoFocus={setup.isAdded(id)}
          />
        </View>
        <View class="min-w-0 flex-1 gap-1">
          <Input
            label={`Value of ${called()}`}
            hideLabel
            placeholder={example().value}
            ref={setup.input(key("value"))}
            error={setup.error(key("value"))}
            value={props.factor.value}
            onChange={(value) => setup.editRow("factors", id, { value })}
          />
          <If
            when={props.factor.note !== null}
            else={
              <If when={!!props.factor.value.trim()}>
                <View class="items-start">
                  <Button
                    look="quiet"
                    flush="start"
                    label="Add note"
                    spokenLabel={`Add note to ${called()}`}
                    onPress={() => {
                      noteAdded = true;
                      setup.editRow("factors", id, { note: "" });
                    }}
                  />
                </View>
              </If>
            }
          >
            <View class="flex-row items-start gap-2 pt-1">
              <View class="min-w-0 flex-1">
                <Input
                  label={`Note on ${called()}`}
                  hideLabel
                  placeholder="Note, such as why it has this value"
                  ref={setup.input(key("note"))}
                  error={setup.error(key("note"))}
                  value={props.factor.note ?? ""}
                  onChange={(note) => setup.editRow("factors", id, { note })}
                  autoFocus={noteAdded}
                />
              </View>
              <RemoveButton
                label={`Remove note of ${called()}`}
                onPress={() => setup.removeNote(id, `Note of factor ${props.index + 1}`)}
              />
            </View>
          </If>
        </View>
        <RemoveButton
          label={`Remove ${called()}`}
          onPress={() => setup.removeRow("factors", id, `Factor ${props.index + 1}`)}
        />
      </View>
    </Anchor>
  );
}

export function FactorsSection(props: { setup: Setup }) {
  const { setup } = props;
  const rows = () => setup.form().factors;
  return (
    <Section title="Factors (optional)" help="Details you may want to change and compare, such as a price.">
      <If when={rows().length > 0 || setup.removal("factors") !== undefined}>
        <View class="gap-1.5">
          <If when={rows().length > 0}>
            <View class="flex-row gap-2">
              <ColumnLabel label="Name" class="w-[190px]" />
              <ColumnLabel label="Value" class="flex-1" />
            </View>
          </If>
          <View class="gap-2">
            <Each of={rows()} key={(factor) => factor.id}>
              {(factor, index) => (
                <>
                  <RemovedNotice setup={setup} list="factors" at={index()} />
                  <Factor setup={setup} factor={factor()} index={index()} />
                </>
              )}
            </Each>
            <RemovedNotice setup={setup} list="factors" at={rows().length} />
          </View>
        </View>
      </If>
      <View class="flex-row">
        <Button
          label="Add factor"
          icon={Plus}
          disabled={rows().length >= LIMITS.factors}
          tooltip={rows().length >= LIMITS.factors ? `At most ${LIMITS.factors} factors` : undefined}
          onPress={() => setup.addRow("factors", newFactor())}
        />
      </View>
    </Section>
  );
}
