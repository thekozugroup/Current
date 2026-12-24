import { signal, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { LIMITS } from "../../api/limits";
import { EndpointsUnread } from "../../endpoints/EndpointsUnread";
import { ENDPOINT_IN_SHORT, NO_KNOWN_MODELS, untestedHint, WHICH_MODEL } from "../../endpoints/words";
import { noProviders, providers, providersState } from "../../state/providers";
import { Button, Checkbox, Disclosure, Notice, NumberField, RemoteText, Select, Spoken, SuggestField } from "../../ui";
import { Anchor, Section } from "./parts";
import type { Uses } from "./setup";

/** The last choice of the endpoint select. No endpoint has it as its id. */
const ADD_ENDPOINT = "add-endpoint";

export function ModelSection(props: { setup: Uses<"draft" | "edits" | "problems" | "suggestions" | "models"> }) {
  const { setup } = props;
  /** How wide the buttons beside each of the two fields are. The narrower ones get the room of the others, so both fields end on one line. */
  const [besideEndpoint, besideModel] = [signal(0), signal(0)];
  const deleted = () => setup.draft.form().providerId !== null && setup.draft.provider() === null;
  const untested = () => {
    const provider = setup.draft.provider();
    return provider ? untestedHint(provider) : undefined;
  };
  const defaultModel = () => setup.draft.provider()?.defaultModel ?? "";
  /** What to do while neither the endpoint nor the person has chosen a model. */
  const unchosen = () => {
    if (setup.draft.form().model.trim() || defaultModel()) return undefined;
    return setup.draft.provider()?.models.length ? WHICH_MODEL : "Fetch its models, then choose one.";
  };
  return (
    <Section title="Model" help={noProviders() ? ENDPOINT_IN_SHORT : "The AI model that plays the people."}>
      <Anchor at={setup.problems.anchor("providerId")}>
        <If
          when={providers().length > 0}
          else={
            <If
              when={providersState() === "failed"}
              else={
                <View class="gap-3">
                  <If when={!!setup.problems.error("providerId")}>
                    <Notice live tone="danger" message="Add an endpoint, or save this as a draft." />
                  </If>
                  <View class="flex-row">
                    <Button ref={setup.problems.input("providerId")} label="Add endpoint…" icon={Plus} onPress={setup.models.addProvider} />
                  </View>
                </View>
              }
            >
              <EndpointsUnread focusNext={() => setup.problems.focus("providerId")} />
            </If>
          }
        >
          <View class="gap-2">
            <Select
              label="Endpoint"
              testID="setup-endpoint"
              placeholder="Choose an endpoint"
              options={[
                ...providers().map((one) => ({ value: one.id, label: one.name })),
                { value: ADD_ENDPOINT, label: "Add endpoint…" },
              ]}
              value={setup.draft.provider()?.id ?? null}
              ref={setup.problems.input("providerId")}
              hint={setup.suggestions.hint("providerId") ?? (setup.models.tested() ? undefined : untested())}
              error={setup.problems.error("providerId") ?? (deleted() ? "This endpoint was deleted. Choose another one." : undefined)}
              trailing={
                <If when={setup.draft.provider()}>
                  {(provider) => (
                    <View class="flex-row" style={{ minWidth: besideModel() }}>
                      <View class="flex-row gap-2" onLayout={({ bounds }) => besideEndpoint.set(bounds.size.width)}>
                        <Button
                          label={setup.models.testing() ? "Testing…" : "Test"}
                          spokenLabel={`Test ${provider().name}`}
                          busy={setup.models.testing()}
                          onPress={() => void setup.models.test()}
                        />
                        <Button label="Edit…" spokenLabel={`Edit ${provider().name}`} onPress={setup.models.edit} />
                      </View>
                    </View>
                  )}
                </If>
              }
              onChange={(value) => (value === ADD_ENDPOINT ? setup.models.addProvider() : setup.models.chooseProvider(value))}
            />
            <If when={setup.models.tested()}>
              {(result) => <Notice live tone={result().tone} message={result().message} remoteText={result().remoteText} />}
            </If>
          </View>
        </If>
      </Anchor>
      <If when={setup.draft.provider() !== null}>
        <Anchor at={setup.problems.anchor("model")}>
          <View class="gap-1">
            <SuggestField
              label="Model"
              testID="setup-model"
              placeholder={defaultModel() ? `${defaultModel()} (default)` : "Choose or type a model"}
              suggestions={setup.draft.provider()?.models ?? []}
              empty={NO_KNOWN_MODELS}
              hint={setup.models.note()?.text ?? setup.suggestions.hint("model") ?? unchosen()}
              spokenHint={setup.draft.form().model === "" && defaultModel() ? `Left empty, ${defaultModel()} is used.` : undefined}
              ref={setup.problems.input("model")}
              error={setup.problems.error("model") ?? (setup.models.note()?.error ? setup.models.note()?.text : undefined)}
              value={setup.draft.form().model}
              onChange={setup.models.chooseModel}
              trailing={
                <View style={{ minWidth: besideEndpoint() }} onLayout={({ bounds }) => besideModel.set(bounds.size.width)}>
                  <Button
                    label={setup.models.busy() ? "Fetching models…" : "Fetch models"}
                    busy={setup.models.busy()}
                    tooltip="Asks the endpoint which models it has"
                    onPress={() => void setup.models.load()}
                  />
                </View>
              }
            />
            <Spoken text={setup.models.note()?.text ?? ""} />
            <RemoteText text={setup.problems.error("model") ? null : setup.models.note()?.remoteText} />
          </View>
        </Anchor>
      </If>
    </Section>
  );
}

export function AdvancedSection(props: { setup: Uses<"draft" | "edits" | "problems" | "advanced"> }) {
  const { setup } = props;
  const form = () => setup.draft.form();
  return (
    <Disclosure
      title="Advanced"
      summary="The defaults suit most simulations."
      open={setup.advanced.isOpen()}
      onChange={setup.advanced.setOpen}
      content={
        <View class="gap-4 pt-4">
          <Anchor at={setup.problems.anchor("activeShare")}>
            <NumberField
              label="People active in each round"
              unit="%"
              {...LIMITS.activeShare}
              hint="Everyone takes part in a round with an event."
              ref={setup.problems.input("activeShare")}
              error={setup.problems.error("activeShare")}
              value={form().activeShare}
              onChange={(activeShare) => setup.edits.patch({ activeShare })}
            />
          </Anchor>
          <Checkbox
            label="Ask for first answers twice"
            hint="Shows how much answers vary without any discussion."
            checked={form().stabilityCheck}
            onChange={(stabilityCheck) => setup.edits.patch({ stabilityCheck })}
          />
          <Anchor at={setup.problems.anchor("temperature")}>
            <NumberField
              label="Temperature"
              {...LIMITS.temperature}
              hint="Higher values make people answer less alike."
              ref={setup.problems.input("temperature")}
              error={setup.problems.error("temperature")}
              value={form().temperature}
              onChange={(temperature) => setup.edits.patch({ temperature })}
            />
          </Anchor>
          <Anchor at={setup.problems.anchor("concurrency")}>
            <NumberField
              label="Requests at once"
              {...LIMITS.concurrency}
              hint="Lower this if the endpoint limits requests."
              ref={setup.problems.input("concurrency")}
              error={setup.problems.error("concurrency")}
              value={form().concurrency}
              onChange={(concurrency) => setup.edits.patch({ concurrency })}
            />
          </Anchor>
          <Anchor at={setup.problems.anchor("seed")}>
            <NumberField
              plain
              label="Seed"
              width={160}
              {...LIMITS.seed}
              placeholder="Picked at the start"
              hint="The same seed gives the same mix of people."
              ref={setup.problems.input("seed")}
              error={setup.problems.error("seed")}
              value={form().seed}
              onChange={(seed) => setup.edits.patch({ seed })}
            />
          </Anchor>
        </View>
      }
    />
  );
}
