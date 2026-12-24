import { keymap, Scroll, untracked, View } from "nsh";
import { LIMITS } from "../../api/limits";
import { NO_KNOWN_MODELS, WHICH_MODEL } from "../../endpoints/words";
import { closeEndpointSheet, endpointTask, type EndpointTask } from "../../state/providers";
import { Button, DialogTitle, Disclosure, type Focusable, grown, Input, Notice, NumberField, Panel, Select, SuggestField, WebLink } from "../../ui";
import { createEndpointForm, edit, type EndpointForm } from "./endpoint-form";
import { Address } from "./EndpointAddress";
import { Headers } from "./EndpointHeaders";
import { ApiKey } from "./EndpointKey";

/** By when a list has closed and the system has moved the focus on from it, in milliseconds. */
const LIST_CLOSED_AFTER = 100;

function StartFrom(props: { form: EndpointForm; onChosen: () => void }) {
  const { form } = props;
  return (
    <View class="gap-1">
      <Select
        label="Service"
        testID="endpoint-preset"
        placeholder="Choose a service"
        options={form.presets().map((one) => ({ value: one.id, label: one.local ? `${one.name} (on this computer)` : one.name }))}
        hint={form.picked() === null ? "Most need an account. Those on this computer do not." : undefined}
        value={form.picked()?.id ?? null}
        onChange={(id) => {
          const next = form.presets().find((one) => one.id === id);
          if (!next) return;
          form.start(next);
          props.onChosen();
        }}
      />
      <If when={form.asksForKey() ? undefined : form.picked()?.url}>
        {(url) => <WebLink label={`Download ${form.picked()?.name}`} url={url()} />}
      </If>
    </View>
  );
}

/** What the lists call the endpoint. A known service has a name already. */
function Name(props: { form: EndpointForm }) {
  const { form } = props;
  return (
    <Input
      label="Name"
      testID="endpoint-name"
      placeholder="Office server"
      error={form.errors().name}
      value={form.name()}
      onSubmit={() => void form.save()}
      onChange={edit(form, "name", form.name.set)}
    />
  );
}

/** What few people need to look at. For a known service that includes its name and address. */
function Advanced(props: { form: EndpointForm }) {
  const { form } = props;
  return (
    <Disclosure
      size="field"
      title="Advanced"
      open={form.advancedOpen()}
      onChange={form.advancedOpen.set}
      content={
        <View class="gap-4 pt-3">
          <If when={form.service() !== null}>
            <Name form={form} />
            <Address form={form} />
          </If>
          <If when={!form.asksForKey()}>
            <ApiKey form={form} />
          </If>
          <Input
            literal
            label="Read the key from an environment variable"
            testID="endpoint-env"
            placeholder={form.service()?.apiKeyEnv ?? "OPENAI_API_KEY"}
            hint={form.hasKey() ? "A saved key is used first." : "The variable’s name, not the key."}
            error={form.errors().apiKeyEnv}
            value={form.apiKeyEnv()}
            onSubmit={() => void form.save()}
            onChange={edit(form, "apiKeyEnv", form.apiKeyEnv.set)}
          />
          <Headers form={form} />
          <NumberField
            label="Timeout in seconds"
            {...LIMITS.timeout}
            hint="How long to wait for one reply."
            error={form.errors().timeoutSecs}
            value={form.timeout()}
            onChange={(seconds) => {
              form.timeout.set(seconds);
              form.touch("timeoutSecs");
            }}
          />
        </View>
      }
    />
  );
}

/** The connection test with what came of it, and saving. */
function Footer(props: { form: EndpointForm; ready: boolean }) {
  const { form } = props;
  return (
    <View class="gap-3 border-t border-border px-5 py-3">
      <If when={form.result()}>{(result) => <Notice live tone={result().tone} message={result().message} remoteText={result().remoteText} />}</If>
      <If when={form.warning()}>{(warning) => <Notice live tone="warning" message={warning()} />}</If>
      <View class="flex-row items-center gap-2">
        <View class="flex-1 flex-row">
          <If when={form.started()}>
            <Button
              label={form.busy() === "test" ? "Testing connection…" : "Test connection"}
              disabled={!props.ready}
              onPress={() => void form.test()}
            />
          </If>
        </View>
        <Button label="Cancel" onPress={closeEndpointSheet} />
        <Button
          look="primary"
          label={form.isNew ? "Add endpoint" : "Save endpoint"}
          testID="endpoint-save"
          disabled={!props.ready}
          onPress={() => void form.save()}
        />
      </View>
    </View>
  );
}

function SheetContent(props: { task: EndpointTask }) {
  const { provider, onSaved } = untracked(() => props.task);
  const form = createEndpointForm(provider, (saved) => {
    closeEndpointSheet();
    onSaved?.(saved);
  });
  let address: Focusable | undefined;
  let key: Focusable | undefined;
  /** Puts the cursor in the first field a chosen service leaves to fill in, once the list has closed. */
  const toFirstField = (): void => {
    setTimeout(() => (form.service() === null ? address : form.asksForKey() ? key : undefined)?.focus(), LIST_CLOSED_AFTER);
  };
  const ready = () => form.started() && form.busy() === null;
  // Return saves, as the filled button says. A text field and a focused control take the key themselves.
  keymap.bind("enter", () => void (ready() && form.save()), { when: "notEditing" });
  // Before the page under the sheet does something else with the key.
  keymap.bind("escape", closeEndpointSheet, { when: "notEditing" });
  return (
    <>
      <View class="px-5 pb-3 pt-5">
        <DialogTitle>{provider ? `Edit ${provider.name}` : "Add endpoint"}</DialogTitle>
      </View>
      <Scroll class="shrink">
        <View class="gap-4 px-5 pb-5">
          <If when={form.isNew}>
            <StartFrom form={form} onChosen={toFirstField} />
          </If>
          <If when={form.started()}>
            <If when={form.service() === null}>
              <Address form={form} input={(field) => (address = field)} />
            </If>
            <If when={form.asksForKey()}>
              <ApiKey form={form} input={(field) => (key = field)} />
            </If>
            <SuggestField
              label="Default model"
              testID="endpoint-model"
              placeholder="Choose or type a model"
              hint={form.defaultModel() ? undefined : WHICH_MODEL}
              spokenHint="New simulations start with it."
              suggestions={form.models()}
              empty={NO_KNOWN_MODELS}
              error={form.errors().defaultModel}
              value={form.defaultModel()}
              onChange={edit(form, "defaultModel", form.defaultModel.set)}
              trailing={
                <Button
                  label={form.busy() === "models" ? "Fetching models…" : "Fetch models"}
                  disabled={form.busy() !== null}
                  onPress={() => void form.fetch()}
                />
              }
            />
            <If when={form.service() === null}>
              <Name form={form} />
            </If>
            <Advanced form={form} />
          </If>
        </View>
      </Scroll>
      <Footer form={form} ready={ready()} />
    </>
  );
}

/** Adds or changes an endpoint, over any page. A press outside does not close it, as that would lose a pasted key. */
export function EndpointSheet() {
  return (
    <Panel
      open={endpointTask() !== null}
      onClose={closeEndpointSheet}
      label={endpointTask()?.provider ? "Edit endpoint" : "Add endpoint"}
      stays
      class="max-h-[92%] overflow-hidden"
      width={grown(520)}
    >
      <If when={endpointTask()}>{(task) => <SheetContent task={task()} />}</If>
    </Panel>
  );
}
