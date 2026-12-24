/** The first parts of the form: where the simulation goes, what it asks, and the conditions it runs under. */
import { untracked, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { LIMITS } from "../../api/limits";
import { spaces } from "../../state/library";
import { Button, grown, Input, Select } from "../../ui";
import { addKey, errorKey, nameFrom, newFactor, type FactorRow } from "./form";
import { Anchor, ColumnLabel, exampleAt, RemoveButton, RemovedNotice, Section } from "./parts";
import type { Uses } from "./setup";

/** The last choice of the space select. No space has it as its id. */
const NEW_SPACE = "new-space";
/** What a space is for, which its name does not say to someone who cannot see the sidebar. */
const ABOUT_SPACES = "Keeps related simulations together.";
/** Two inputs side by side. A third takes a row of its own. */
const half = "min-w-[280px] flex-1";

export function BasicsSection(props: { setup: Uses<"draft" | "edits" | "problems"> }) {
  const { setup } = props;
  const naming = () => setup.draft.newSpace() !== null;
  return (
    <Section title="Basics">
      <View class="flex-row flex-wrap items-start gap-x-3 gap-y-4">
        <If when={spaces().length > 0}>
          <View ref={setup.problems.anchor("space")} class={half}>
            <Select
              label="Space"
              testID="setup-space"
              ref={setup.problems.input("space")}
              placeholder="Choose a space"
              spokenHint={ABOUT_SPACES}
              error={naming() ? undefined : setup.problems.error("space")}
              options={[
                ...spaces().map((space) => ({ value: space.id, label: space.name })),
                { value: NEW_SPACE, label: "New space…" },
              ]}
              value={naming() ? NEW_SPACE : setup.draft.space()}
              onChange={(value) => setup.edits.chooseSpace(value === NEW_SPACE ? { newName: "" } : { id: value })}
            />
          </View>
        </If>
        <If when={naming()}>
          <View ref={setup.problems.anchor("space")} class={half}>
            <Input
              label={spaces().length > 0 ? "Name of the new space" : "Space"}
              testID="setup-new-space"
              ref={setup.problems.input("space")}
              placeholder="Membership"
              spokenHint={ABOUT_SPACES}
              error={setup.problems.error("space")}
              value={setup.draft.newSpace() ?? ""}
              onChange={(newName) => setup.edits.chooseSpace({ newName })}
              autoFocus={spaces().length > 0}
            />
          </View>
        </If>
        <View ref={setup.problems.anchor("name")} class={half}>
          <Input
            label="Name (optional)"
            testID="setup-name"
            ref={setup.problems.input("name")}
            placeholder={setup.draft.form().question.trim() ? nameFrom(setup.draft.form().question) : "Fee rise to $55"}
            error={setup.problems.error("name")}
            value={setup.draft.name()}
            onChange={setup.edits.rename}
          />
        </View>
      </View>
    </Section>
  );
}

export function QuestionSection(props: { setup: Uses<"draft" | "edits" | "problems" | "suggestions"> }) {
  const { setup } = props;
  const isNew = untracked(setup.draft.id) === null;
  return (
    <Section title="Question">
      <Anchor at={setup.problems.anchor("question")}>
        <Input
          label="What do you want to find out?"
          testID="setup-question"
          ref={setup.problems.input("question")}
          lines={3}
          // The one thing a new simulation needs, so typing can start at once.
          autoFocus={isNew}
          placeholder="How will members react if the co-op raises its annual fee from $40 to $55?"
          hint={setup.suggestions.hint("question")}
          error={setup.problems.error("question")}
          value={setup.draft.form().question}
          onChange={(question) => setup.edits.patch({ question })}
        />
      </Anchor>
      <Anchor at={setup.problems.anchor("context")}>
        <Input
          label="Background (optional)"
          testID="setup-context"
          ref={setup.problems.input("context")}
          lines={5}
          placeholder="The co-op has 2,300 members. The fee has been $40 since 2016. Rent for the shop went up 18% this year."
          hint="Facts everyone in the simulation knows."
          error={setup.problems.error("context")}
          value={setup.draft.form().context}
          onChange={(context) => setup.edits.patch({ context })}
        />
      </Anchor>
    </Section>
  );
}

const examples = [
  { name: "Annual fee", value: "$55, up from $40" },
  { name: "Start date", value: "1 March" },
  { name: "Discount", value: "Half price for students" },
] as const;

function Factor(props: { setup: Uses<"edits" | "problems">; factor: FactorRow; index: number }) {
  const { setup } = props;
  const { id } = props.factor;
  const called = () => props.factor.name.trim() || `factor ${props.index + 1}`;
  const example = () => exampleAt(examples, props.index);
  /** A note asked for here takes the focus. One that came with the setup does not. */
  let noteAdded = false;
  const key = (input: string) => errorKey("factors", id, input);
  return (
    <Anchor at={setup.problems.anchor(`factors.${id}`)}>
      <View class="flex-row items-start gap-2">
        <View style={{ width: grown(190) }}>
          <Input
            label={`Name of factor ${props.index + 1}`}
            hideLabel
            placeholder={example().name}
            ref={setup.problems.input(key("name"))}
            error={setup.problems.error(key("name"))}
            value={props.factor.name}
            onChange={(name) => setup.edits.editRow("factors", id, { name })}
            autoFocus={setup.edits.isAdded(id)}
          />
        </View>
        <View class="min-w-0 flex-1 gap-1">
          <Input
            label={`Value of ${called()}`}
            hideLabel
            placeholder={example().value}
            ref={setup.problems.input(key("value"))}
            error={setup.problems.error(key("value"))}
            value={props.factor.value}
            onChange={(value) => setup.edits.editRow("factors", id, { value })}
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
                      setup.edits.editRow("factors", id, { note: "" });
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
                  ref={setup.problems.input(key("note"))}
                  error={setup.problems.error(key("note"))}
                  value={props.factor.note ?? ""}
                  onChange={(note) => setup.edits.editRow("factors", id, { note })}
                  autoFocus={noteAdded}
                />
              </View>
              <RemoveButton
                label={`Remove note of ${called()}`}
                onPress={() => setup.edits.removeNote(id, `Note of factor ${props.index + 1}`)}
              />
            </View>
          </If>
        </View>
        <RemoveButton
          label={`Remove ${called()}`}
          onPress={() => setup.edits.removeRow("factors", id, `Factor ${props.index + 1}`)}
        />
      </View>
    </Anchor>
  );
}

export function FactorsSection(props: { setup: Uses<"draft" | "edits" | "problems"> }) {
  const { setup } = props;
  const rows = () => setup.draft.form().factors;
  return (
    <Section title="Factors (optional)" help="Details you may want to change and compare, such as a price.">
      <If when={rows().length > 0 || setup.edits.removal("factors") !== undefined}>
        <View class="gap-1.5">
          <If when={rows().length > 0}>
            <View class="flex-row gap-2">
              <ColumnLabel label="Name" width={grown(190)} />
              <ColumnLabel label="Value" />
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
          ref={setup.problems.input(addKey("factors"))}
          label="Add factor"
          icon={Plus}
          disabled={rows().length >= LIMITS.factors}
          tooltip={rows().length >= LIMITS.factors ? `At most ${LIMITS.factors} factors` : undefined}
          onPress={() => setup.edits.addRow("factors", newFactor())}
        />
      </View>
    </Section>
  );
}
