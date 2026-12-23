import { batch, computed, resource, Scroll, signal, Text, untracked, View } from "nsh";
import { Dialog as BaseDialog } from "nsh/base";
import { Plus, X } from "nsh-icon-lucide";
import { normalizeError, request } from "../../api/client";
import type { Provider, ProviderDraft, ProviderKind, ProviderPreset } from "../../api/types";
import { closeEndpointSheet, endpointTask, refreshProviders, type EndpointTask } from "../../state/providers";
import {
  Button,
  Disclosure,
  FieldLabel,
  FieldMessage,
  IconButton,
  Input,
  Notice,
  NumberField,
  SegmentedControl,
  Select,
  SuggestField,
  WebLink,
  type NoticeTone,
  type Option,
} from "../../ui";
import { testMessage } from "./endpoints";

const kinds: Option<ProviderKind>[] = [
  { value: "openai", label: "OpenAI-compatible" },
  { value: "anthropic", label: "Anthropic" },
];
/** What the core shows for a header value it keeps secret, and takes to mean "as it was". */
const HIDDEN = "[hidden]";
const DEFAULT_TIMEOUT = 120;

interface HeaderRow {
  id: number;
  name: string;
  value: string;
  /** The core has a value it does not show. */
  kept: boolean;
}

function createEndpointForm(provider: Provider | null) {
  let rows = 0;
  const headerRow = (name = "", value = ""): HeaderRow => ({
    id: ++rows,
    name,
    value: value === HIDDEN ? "" : value,
    kept: value === HIDDEN,
  });
  const preset = signal<ProviderPreset | null>(null);
  const name = signal(provider?.name ?? "");
  const kind = signal<ProviderKind>(provider?.kind ?? "openai");
  const baseUrl = signal(provider?.baseUrl ?? "");
  const apiKey = signal("");
  /** Whether saving removes the key the core has. */
  const removeKey = signal(false);
  const apiKeyEnv = signal(provider?.apiKeyEnv ?? "");
  const defaultModel = signal(provider?.defaultModel ?? "");
  const models = signal<string[]>(provider?.models ?? []);
  const headers = signal<HeaderRow[]>(
    Object.entries(provider?.headers ?? {}).map(([header, value]) => headerRow(header, value)),
  );
  const timeout = signal<number | null>(provider?.timeoutSecs ?? DEFAULT_TIMEOUT);
  const errors = signal<Record<string, string>>({});
  const result = signal<{ tone: NoticeTone; message: string } | null>(null);
  const warning = signal<string | null>(provider?.warning ?? null);
  const busy = signal<"test" | "models" | "save" | null>(null);

  const draft = computed<ProviderDraft>(() => ({
    name: name(),
    kind: kind(),
    baseUrl: baseUrl(),
    defaultModel: defaultModel(),
    models: models(),
    headers: Object.fromEntries(
      headers()
        .filter((header) => header.name.trim())
        .map((header) => [header.name.trim(), header.kept && !header.value ? HIDDEN : header.value]),
    ),
    ...(apiKey().trim() ? { apiKey: apiKey() } : removeKey() ? { apiKey: "" } : {}),
    apiKeyEnv: apiKeyEnv().trim(),
    timeoutSecs: timeout() ?? DEFAULT_TIMEOUT,
  }));

  /** Shows a failure at the inputs it names, else under the form. */
  const showFailure = (reason: unknown): void => {
    const { fields, message } = normalizeError(reason);
    batch(() => {
      errors.set(Object.fromEntries(fields.map((field) => [field.field.replace(/^draft\./, ""), field.message])));
      result.set(fields.length > 0 ? null : { tone: "danger", message });
    });
  };
  const during = async (what: "test" | "models" | "save", work: () => Promise<void>): Promise<void> => {
    if (busy() !== null) return;
    batch(() => {
      busy.set(what);
      result.set(null);
      errors.set({});
    });
    try {
      await work();
    } catch (reason) {
      showFailure(reason);
    } finally {
      busy.set(null);
    }
  };
  const listModels = async (): Promise<string[]> => {
    const found = (await request("providers/models", { id: provider?.id, draft: draft() })).models;
    if (found.length > 0) models.set(found);
    return found;
  };

  return {
    isNew: provider === null,
    hasKey: () => provider?.keySource === "stored" && !removeKey(),
    preset,
    name,
    kind,
    baseUrl,
    apiKey,
    removeKey,
    apiKeyEnv,
    defaultModel,
    models,
    headers,
    timeout,
    errors,
    result,
    warning,
    busy,
    headerRow,
    /** Fills the form from a preset. What names no particular service stays. */
    start: (next: ProviderPreset): void => {
      const before = preset();
      batch(() => {
        preset.set(next);
        if (!name().trim() || name() === before?.name) name.set(next.id === "custom" ? "" : next.name);
        kind.set(next.kind);
        baseUrl.set(next.baseUrl);
        defaultModel.set("");
        models.set([]);
        errors.set({});
        result.set(null);
        warning.set(null);
      });
    },
    /** Forgets what an answer said about `field`, as it is being changed. */
    touch: (field: string): void => {
      if (result() !== null) result.set(null);
      if (field in errors()) {
        errors.set(Object.fromEntries(Object.entries(errors()).filter(([key]) => key !== field)));
      }
    },
    test: () =>
      during("test", async () => {
        const answer = await request("providers/test", { id: provider?.id, draft: draft() });
        batch(() => {
          warning.set(answer.warning);
          result.set(testMessage(answer));
          // The model that answered is a good one to start with.
          if (answer.ok && !defaultModel()) defaultModel.set(answer.model);
        });
      }),
    fetch: () =>
      during("models", async () => {
        const found = await listModels();
        const text = `${found.length} ${found.length === 1 ? "model" : "models"} found. Choose one, or type a name.`;
        result.set(
          found.length > 0
            ? { tone: "success", message: text }
            : { tone: "warning", message: "The endpoint lists no models. Type the model name." },
        );
      }),
    save: (done: (saved: Provider) => void) =>
      during("save", async () => {
        const saved = await (provider
          ? request("providers/update", { id: provider.id, ...draft() })
          : request("providers/create", draft()));
        await refreshProviders();
        done(saved);
      }),
  };
}

function SheetContent(props: { task: EndpointTask }) {
  const { provider, onSaved } = untracked(() => props.task);
  const form = createEndpointForm(provider);
  const presets = resource(() => request("providers/presets"));
  const advanced = signal((provider ? Object.keys(provider.headers).length : 0) > 0);
  const chosen = () => form.preset();
  const save = () =>
    void form.save((saved) => {
      closeEndpointSheet();
      onSaved?.(saved);
    });
  const edit = (field: string, set: (value: string) => void) => (value: string) => {
    set(value);
    form.touch(field);
  };
  return (
    <>
      <View class="px-5 pb-3 pt-5">
        <Text role="header" class="text-base font-semibold text-foreground">
          {provider ? `Edit ${provider.name}` : "Add endpoint"}
        </Text>
      </View>
      <Scroll class="shrink">
        <View class="gap-4 px-5 pb-5">
          <If when={form.isNew}>
            <View class="gap-1.5">
              <Select
                label="Start from"
                testID="endpoint-preset"
                placeholder="Choose a service or a custom endpoint"
                options={(presets() ?? []).map((one) => ({ value: one.id, label: one.name }))}
                value={chosen()?.id ?? null}
                onChange={(id) => {
                  const next = presets()?.find((one) => one.id === id);
                  if (next) form.start(next);
                }}
              />
              <If when={chosen()?.url}>
                {(url) => (
                  <WebLink
                    label={chosen()?.needsKey ? `Get a key from ${chosen()?.name}` : `Download ${chosen()?.name}`}
                    url={url()}
                  />
                )}
              </If>
            </View>
          </If>
          <Input
            label="Name"
            testID="endpoint-name"
            placeholder="OpenAI"
            error={form.errors().name}
            value={form.name()}
            onChange={edit("name", form.name.set)}
          />
          <View class="gap-1.5">
            <FieldLabel label="Kind" />
            <SegmentedControl
              label="Kind"
              options={kinds}
              value={form.kind()}
              onChange={(kind) => {
                form.kind.set(kind);
                form.touch("kind");
              }}
            />
          </View>
          <Input
            literal
            label="Base URL"
            testID="endpoint-url"
            placeholder="https://api.example.com/v1"
            hint="The address before /chat/completions or /v1/messages."
            error={form.errors().baseUrl}
            value={form.baseUrl()}
            onChange={edit("baseUrl", form.baseUrl.set)}
          />
          <View class="gap-2">
            <Input
              literal
              masked
              label={chosen() && !chosen()!.needsKey && chosen()!.id !== "custom" ? "API key (not needed)" : "API key"}
              testID="endpoint-key"
              placeholder={form.hasKey() ? "Saved. Leave empty to keep it." : ""}
              hint={
                form.removeKey()
                  ? "The saved key is removed when you save."
                  : "Kept in a file on this computer that only you can read."
              }
              error={form.errors().apiKey}
              value={form.apiKey()}
              onChange={edit("apiKey", form.apiKey.set)}
            />
            <If when={form.hasKey() && !form.apiKey()}>
              <Button label="Remove saved key" onPress={() => form.removeKey.set(true)} />
            </If>
          </View>
          <Input
            literal
            label="Or read the key from an environment variable"
            testID="endpoint-env"
            placeholder={chosen()?.apiKeyEnv ?? "OPENAI_API_KEY"}
            hint="The variable's name, not the key. A saved key is used first."
            error={form.errors().apiKeyEnv}
            value={form.apiKeyEnv()}
            onChange={edit("apiKeyEnv", form.apiKeyEnv.set)}
          />
          <View class="flex-row items-start gap-2">
            <View class="min-w-0 flex-1">
              <SuggestField
                label="Default model"
                testID="endpoint-model"
                placeholder="Choose or type a model"
                hint="New simulations start with it."
                suggestions={form.models()}
                empty="No known models. Fetch them or type a name."
                error={form.errors().defaultModel}
                value={form.defaultModel()}
                onChange={edit("defaultModel", form.defaultModel.set)}
              />
            </View>
            <View class="pt-[22px]">
              <Button
                label={form.busy() === "models" ? "Fetching models…" : "Fetch models"}
                disabled={form.busy() !== null}
                onPress={() => void form.fetch()}
              />
            </View>
          </View>
          <Disclosure
            size="field"
            title="Advanced"
            open={advanced() || !!form.errors().headers || !!form.errors().timeoutSecs}
            onChange={advanced.set}
            content={
              <View class="gap-4 pt-3">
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
                          <View class="w-[160px]">
                            <Input
                              literal
                              hideLabel
                              label={`Name of header ${index() + 1}`}
                              placeholder="X-Title"
                              value={header().name}
                              onChange={(next) => change({ name: next })}
                            />
                          </View>
                          <View class="min-w-0 flex-1">
                            <Input
                              literal
                              hideLabel
                              label={`Value of header ${index() + 1}`}
                              placeholder={header().kept ? "Saved. Leave empty to keep it." : "Value"}
                              value={header().value}
                              onChange={(value) => change({ value })}
                            />
                          </View>
                          <IconButton
                            icon={X}
                            label={`Remove header ${index() + 1}`}
                            onPress={() => form.headers.set(form.headers().filter((one) => one.id !== header().id))}
                          />
                        </View>
                      );
                    }}
                  </Each>
                  <FieldMessage
                    error={form.errors().headers}
                    hint="Sent with every request. Values are kept with your keys."
                  />
                  <Button
                    label="Add header"
                    look="quiet"
                    icon={Plus}
                    onPress={() => form.headers.set([...form.headers(), form.headerRow()])}
                  />
                </View>
                <NumberField
                  label="Timeout in seconds"
                  min={5}
                  max={1800}
                  step={5}
                  hint="How long to wait for one reply. Raise it for a slow model on your own machine."
                  error={form.errors().timeoutSecs}
                  value={form.timeout()}
                  onChange={form.timeout.set}
                />
              </View>
            }
          />
        </View>
      </Scroll>
      <View class="gap-3 border-t border-border px-5 py-3">
        <If when={form.result()}>{(result) => <Notice live tone={result().tone} message={result().message} />}</If>
        <If when={form.warning()}>{(warning) => <Notice live tone="warning" message={warning()} />}</If>
        <View class="flex-row items-center gap-2">
          <View class="flex-1">
            <Button
              label={form.busy() === "test" ? "Testing connection…" : "Test connection"}
              disabled={form.busy() !== null}
              onPress={() => void form.test()}
            />
          </View>
          <Button label="Cancel" onPress={closeEndpointSheet} />
          <Button
            look="primary"
            label={provider ? "Save endpoint" : "Add endpoint"}
            testID="endpoint-save"
            disabled={form.busy() !== null}
            onPress={save}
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
      class="m-auto max-h-[92%] w-[520px] overflow-hidden rounded-(--radius-sheet) border border-border bg-popover shadow-xl"
    >
      <If when={endpointTask()}>{(task) => <SheetContent task={task()} />}</If>
    </BaseDialog>
  );
}
