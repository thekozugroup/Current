import { keymap, Scroll, untracked, View } from "nsh";
import { Dialog as BaseDialog } from "nsh/base";
import { Plus, X } from "nsh-icon-lucide";
import { LIMITS } from "../../api/limits";
import type { ProviderKind } from "../../api/types";
import { closeEndpointSheet, endpointTask, type EndpointTask } from "../../state/providers";
import {
  Button,
  DialogTitle,
  Disclosure,
  FieldLabel,
  FieldMessage,
  type Focusable,
  grown,
  IconButton,
  Input,
  Notice,
  NumberField,
  SegmentedControl,
  Select,
  SuggestField,
  Surface,
  WebLink,
  type Option,
} from "../../ui";
import { createEndpointForm, type EndpointForm, type HeaderRow } from "./endpoint-form";

const kinds: Option<ProviderKind>[] = [
  { value: "openai", label: "OpenAI-compatible" },
  { value: "anthropic", label: "Anthropic" },
];

/** Sets a value and drops what was said about it. */
const edit = (form: EndpointForm, field: string, set: (value: string) => void) => (value: string) => {
  set(value);
  form.touch(field);
};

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

/** Where the endpoint is and how it is spoken to, which a known service answers by itself. */
function Address(props: { form: EndpointForm; input?: (field: Focusable) => void }) {
  const { form } = props;
  const addressHint = () => `Leave out ${form.kind() === "anthropic" ? "/v1/messages" : "/chat/completions"}.`;
  return (
    <>
      <View class="gap-1.5">
        <FieldLabel label="API format" />
        <SegmentedControl
          label="API format"
          options={kinds}
          value={form.kind()}
          onChange={(kind) => {
            form.kind.set(kind);
            form.touch("kind");
          }}
        />
        <FieldMessage error={form.errors().kind} />
      </View>
      <View class="gap-2">
        <Input
          literal
          label="Base URL"
          testID="endpoint-url"
          ref={props.input}
          placeholder="https://api.example.com/v1"
          hint={form.service() === null ? addressHint() : undefined}
          spokenHint={addressHint()}
          error={form.errors().baseUrl}
          value={form.baseUrl()}
          onSubmit={() => void form.save()}
          onChange={edit(form, "baseUrl", form.baseUrl.set)}
        />
        <If when={form.heldBack()}>
          {(held) => (
            <View class="flex-row">
              <Button
                label={`Send saved ${held().thing} ${held().open ? "unencrypted" : "there"}`}
                spokenLabel={`Send saved ${held().thing} to ${held().host}${held().open ? " unencrypted" : ""}`}
                testID="endpoint-send-saved"
                onPress={form.sendSaved}
              />
            </View>
          )}
        </If>
      </View>
    </>
  );
}

function ApiKey(props: { form: EndpointForm; input?: (field: Focusable) => void }) {
  const { form } = props;
  return (
    <View class="gap-2">
      <Input
        literal
        masked
        label={form.asksForKey() ? "API key" : "API key (optional)"}
        testID="endpoint-key"
        ref={props.input}
        placeholder={form.hasKey() ? "Saved. Leave empty to keep it." : ""}
        hint={
          form.removeKey()
            ? "The saved key is removed when you save."
            : "Kept in a file on this computer that only you can read."
        }
        error={form.errors().apiKey}
        value={form.apiKey()}
        onSubmit={() => void form.save()}
        onChange={edit(form, "apiKey", form.apiKey.set)}
      />
      <If when={form.asksForKey() ? form.picked()?.url : undefined}>
        {(url) => <WebLink label={`Get a key from ${form.picked()?.name}`} url={url()} />}
      </If>
      <If when={form.hasKey() && !form.apiKey()}>
        <View class="flex-row">
          <Button
            label="Remove saved key"
            onPress={() => {
              form.removeKey.set(true);
              form.touch("apiKey");
            }}
          />
        </View>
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

function Headers(props: { form: EndpointForm }) {
  const { form } = props;
  const names = new Map<number, Focusable>();
  let addButton: Focusable | undefined;
  /** Takes a header out and gives the keyboard focus to the one in its place, or to the button that adds one. */
  const remove = (at: number) => {
    const rest = form.headers().filter((_, index) => index !== at);
    form.headers.set(rest);
    form.touch("headers");
    const next = rest[Math.min(at, rest.length - 1)];
    setTimeout(() => (next ? names.get(next.id) : addButton)?.focus(), 0);
  };
  return (
    <View class="gap-2">
      <FieldLabel label="Extra headers" />
      <Each of={form.headers()} key={(header) => header.id}>
        {(header, index) => {
          const change = (next: Partial<HeaderRow>) => {
            form.headers.set(form.headers().map((one) => (one.id === header().id ? { ...one, ...next } : one)));
            form.touch("headers");
          };
          return (
            <View class="flex-row items-start gap-2">
              <View style={{ width: grown(160) }}>
                <Input
                  ref={(field) => void names.set(header().id, field)}
                  literal
                  hideLabel
                  label={`Name of header ${index() + 1}`}
                  placeholder="X-Title"
                  value={header().name}
                  onSubmit={() => void form.save()}
                  onChange={(next) => change({ name: next })}
                />
              </View>
              <View class="min-w-0 flex-1">
                <Input
                  literal
                  masked
                  hideLabel
                  label={`Value of header ${index() + 1}`}
                  placeholder={header().kept ? "Saved. Leave empty to keep it." : "Value"}
                  value={header().value}
                  onSubmit={() => void form.save()}
                  onChange={(value) => change({ value })}
                />
              </View>
              <View class="justify-center" style={{ height: grown(28) }}>
                <IconButton icon={X} label={`Remove header ${index() + 1}`} onPress={() => remove(index())} />
              </View>
            </View>
          );
        }}
      </Each>
      <FieldMessage error={form.errors().headers} hint="Sent with every request. Stored with your keys." />
      <View class="flex-row">
        <Button
          ref={(button) => {
            addButton = button;
          }}
          label="Add header"
          look="quiet"
          flush="start"
          icon={Plus}
          onPress={() => form.headers.set([...form.headers(), form.headerRow()])}
        />
      </View>
    </View>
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
              spokenHint="New simulations start with it."
              suggestions={form.models()}
              empty="No known models. Fetch them or type a name."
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
      <View class="gap-3 border-t border-border px-5 py-3">
        <If when={form.result()}>{(result) => <Notice live tone={result().tone} message={result().message} remoteText={result().remoteText} />}</If>
        <If when={form.warning()}>{(warning) => <Notice live tone="warning" message={warning()} />}</If>
        <View class="flex-row items-center gap-2">
          <View class="flex-1 flex-row">
            <If when={form.started()}>
              <Button
                label={form.busy() === "test" ? "Testing connection…" : "Test connection"}
                disabled={!ready()}
                onPress={() => void form.test()}
              />
            </If>
          </View>
          <Button label="Cancel" onPress={closeEndpointSheet} />
          <Button
            look="primary"
            label={provider ? "Save endpoint" : "Add endpoint"}
            testID="endpoint-save"
            disabled={!ready()}
            onPress={() => void form.save()}
          />
        </View>
      </View>
    </>
  );
}

/** Adds or changes an endpoint, over any page. A press outside does not close it, as that would lose a pasted key. */
export function EndpointSheet() {
  return (
    <BaseDialog
      open={endpointTask() !== null}
      onOpenChange={({ open }) => {
        if (!open) closeEndpointSheet();
      }}
      closeOnBackdropPress={false}
      animation="fade"
      accessibilityLabel={endpointTask()?.provider ? "Edit endpoint" : "Add endpoint"}
      backdropClass="bg-backdrop"
      class="m-auto max-h-[92%] max-w-[92%] overflow-hidden rounded-(--radius-sheet) border border-border bg-popover shadow-xl"
      style={{ width: grown(520) }}
    >
      <Surface.Provider value="popover">
        <If when={endpointTask()}>{(task) => <SheetContent task={task()} />}</If>
      </Surface.Provider>
    </BaseDialog>
  );
}
