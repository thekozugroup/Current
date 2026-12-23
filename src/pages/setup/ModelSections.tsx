import { Text, View } from "nsh";
import { Plus } from "nsh-icon-lucide";
import { addEndpoint, providers, providersError, providersState, refreshProviders } from "../../state/providers";
import { Button, Checkbox, Disclosure, Notice, NumberField, RemoteText, Select, SuggestField } from "../../ui";
import { WHAT_AN_ENDPOINT_IS } from "../settings/endpoints";
import { Anchor, Section } from "./parts";
import type { Setup } from "./setup";

/** The last choice of the endpoint select. No endpoint has it as its id. */
const ADD_ENDPOINT = "add-endpoint";

export function ModelSection(props: { setup: Setup }) {
  const { setup } = props;
  const add = () => addEndpoint((provider) => setup.chooseProvider(provider.id));
  const deleted = () => setup.form().providerId !== null && setup.provider() === null;
  const defaultModel = () => setup.provider()?.defaultModel ?? "";
  return (
    <Section title="Model" help="Which model plays the people. Only endpoints you added in Settings are listed.">
      <Anchor at={setup.anchor("providerId")}>
        <If
          when={providers().length > 0}
          else={
            <If
              when={providersState() === "failed"}
              else={
                <View class="gap-3">
                  <View class="gap-1">
                    <Text class="text-sm text-foreground">No endpoints yet. Add one to run a simulation.</Text>
                    <Text class="text-sm leading-5 text-muted-foreground">{WHAT_AN_ENDPOINT_IS}</Text>
                  </View>
                  <If when={!!setup.error("providerId")}>
                    <Notice live tone="danger" message="Add an endpoint to run this simulation. You can save it as a draft first." />
                  </If>
                  <View class="flex-row">
                    <Button ref={setup.input("providerId")} label="Add endpoint…" icon={Plus} onPress={add} />
                  </View>
                </View>
              }
            >
              <Notice tone="danger" message={providersError()?.message ?? "Your endpoints could not be read."}>
                <Button label="Try again" onPress={() => void refreshProviders()} />
              </Notice>
            </If>
          }
        >
          <Select
            label="Endpoint"
            testID="setup-endpoint"
            placeholder="Choose an endpoint"
            options={[
              ...providers().map((one) => ({ value: one.id, label: one.name })),
              { value: ADD_ENDPOINT, label: "Add endpoint…" },
            ]}
            value={setup.provider()?.id ?? null}
            ref={setup.input("providerId")}
            error={setup.error("providerId") ?? (deleted() ? "The endpoint of this simulation was deleted. Choose another one." : undefined)}
            onChange={(value) => (value === ADD_ENDPOINT ? add() : setup.chooseProvider(value))}
          />
        </If>
      </Anchor>
      <If when={setup.provider() !== null}>
        <Anchor at={setup.anchor("model")}>
          <View class="gap-1">
            <SuggestField
              label="Model"
              testID="setup-model"
              placeholder={defaultModel() || "Choose or type a model"}
              suggestions={setup.provider()?.models ?? []}
              empty="No known models. Fetch them or type a name."
              hint={
                setup.modelsNote()?.text ??
                (setup.form().model === "" && defaultModel() ? `Left empty, ${defaultModel()} is used.` : undefined)
              }
              ref={setup.input("model")}
              error={setup.error("model") ?? (setup.modelsNote()?.error ? setup.modelsNote()!.text : undefined)}
              value={setup.form().model}
              onChange={(model) => setup.patch({ model })}
              trailing={
                <Button
                  label={setup.fetching() ? "Fetching models…" : "Fetch models"}
                  busy={setup.fetching()}
                  tooltip="Asks the endpoint which models it has"
                  onPress={() => void setup.loadModels()}
                />
              }
            />
            <RemoteText text={setup.error("model") ? null : setup.modelsNote()?.remoteText} />
          </View>
        </Anchor>
      </If>
    </Section>
  );
}

export function AdvancedSection(props: { setup: Setup }) {
  const { setup } = props;
  const form = () => setup.form();
  return (
    <Disclosure
      title="Advanced"
      summary="Randomness, speed and repeat checks. The defaults suit most simulations."
      open={setup.advancedOpen()}
      onChange={setup.advancedOpen.set}
      content={
        <View class="gap-4 pt-4">
          <Checkbox
            label="Ask for first answers twice"
            hint="Shows how much answers vary by themselves, so that you can tell a real change of mind from noise."
            checked={form().stabilityCheck}
            onChange={(stabilityCheck) => setup.patch({ stabilityCheck })}
          />
          <Anchor at={setup.anchor("activeShare")}>
            <NumberField
              label="People active in each round"
              unit="%"
              min={10}
              max={100}
              step={5}
              hint="Everyone takes part in a round with an event."
              ref={setup.input("activeShare")}
              error={setup.error("activeShare")}
              value={form().activeShare}
              onChange={(activeShare) => setup.patch({ activeShare })}
            />
          </Anchor>
          <Anchor at={setup.anchor("temperature")}>
            <NumberField
              label="Temperature"
              min={0}
              max={2}
              step={0.1}
              hint="From 0 to 2. Higher values make people answer less alike."
              ref={setup.input("temperature")}
              error={setup.error("temperature")}
              value={form().temperature}
              onChange={(temperature) => setup.patch({ temperature })}
            />
          </Anchor>
          <Anchor at={setup.anchor("concurrency")}>
            <NumberField
              label="Requests at once"
              min={1}
              max={32}
              hint="Lower this when the endpoint limits requests or runs on your own machine."
              ref={setup.input("concurrency")}
              error={setup.error("concurrency")}
              value={form().concurrency}
              onChange={(concurrency) => setup.patch({ concurrency })}
            />
          </Anchor>
          <Anchor at={setup.anchor("seed")}>
            <NumberField
              plain
              label="Seed"
              width={160}
              min={0}
              max={4_294_967_295}
              placeholder="Picked at the start"
              hint="The same seed draws the same mix of people and the same network."
              ref={setup.input("seed")}
              error={setup.error("seed")}
              value={form().seed}
              onChange={(seed) => setup.patch({ seed })}
            />
          </Anchor>
        </View>
      }
    />
  );
}
