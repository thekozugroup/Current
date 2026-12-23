import { batch, cleanup, computed, resource, signal } from "nsh";
import { type ApiError, normalizeError, request } from "../../api/client";
import type { Provider, ProviderDraft, ProviderKind, ProviderPreset } from "../../api/types";
import { createNewest } from "../../state/answers";
import { refreshProviders } from "../../state/providers";
import { counted } from "../../ui";
import { type EndpointResult, fromHere, serviceAt, testMessage } from "./endpoints";

/** What the core shows for a header value it keeps secret, and takes to mean "as it was". */
const HIDDEN = "[hidden]";
const DEFAULT_TIMEOUT = 120;

export interface HeaderRow {
  id: number;
  name: string;
  value: string;
  /** The core has a value it does not show. */
  kept: boolean;
}

/** Starts from nothing. */
const CUSTOM: ProviderPreset = {
  id: "custom",
  name: "Custom endpoint",
  kind: "openai",
  baseUrl: "",
  apiKeyEnv: null,
  needsKey: true,
  local: false,
  url: "",
};

/** Inputs that Advanced holds, by what is known of the endpoint. */
const ALWAYS_ADVANCED = ["apiKeyEnv", "headers", "timeoutSecs"];

/** Inputs that say which endpoint is asked, and how. What it answers is about them. */
const ASKED_WITH = ["kind", "baseUrl", "apiKey", "apiKeyEnv", "headers"];

/** The input that shows a problem with `field` of the draft. The list of models has none of its own. */
const inputFor = (field: string): string => {
  const [first = field] = field.replace(/^draft\./, "").split(/[.[]/);
  return first === "models" ? "defaultModel" : first;
};

/**
 * The state of the endpoint sheet: what it holds, what is wrong with it, and testing and saving it. `onSaved` hears
 * of the endpoint, unless the sheet was closed before it was saved.
 */
export function createEndpointForm(provider: Provider | null, onSaved: (saved: Provider) => void) {
  let rows = 0;
  const headerRow = (name = "", value = ""): HeaderRow => ({
    id: ++rows,
    name,
    value: value === HIDDEN ? "" : value,
    kept: value === HIDDEN,
  });
  const answer = resource(() => request("providers/presets"));
  /** The services to start from, or `undefined` while they are read. Without them there is still the custom one. */
  const presets = computed<ProviderPreset[] | undefined>(() => (answer.error() ? [CUSTOM] : answer()));
  /** What a new endpoint starts from. */
  const picked = signal<ProviderPreset | null>(null);
  /** The known service this is an endpoint of, or `null` for one of the person's own. */
  const service = computed<ProviderPreset | null>(() => {
    if (provider === null) return picked()?.id === "custom" ? null : picked();
    return serviceAt(presets() ?? [], provider.baseUrl);
  });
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
  const result = signal<EndpointResult | null>(null);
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

  const advancedOpen = signal(Object.keys(provider?.headers ?? {}).length > 0);
  /** A service that needs a key asks for it first. One that runs without a key keeps the field in Advanced. */
  const asksForKey = (): boolean => service()?.needsKey !== false;
  const inAdvanced = (field: string): boolean =>
    ALWAYS_ADVANCED.includes(field) ||
    (field === "apiKey" && !asksForKey()) ||
    (["name", "kind", "baseUrl"].includes(field) && service() !== null);

  const inSheet = (result: EndpointResult): EndpointResult =>
    fromHere(result, {
      key: asksForKey() ? "Check the key above" : "Check the key under Advanced",
      timeout: "Raise the timeout under Advanced",
    });

  /** Shows a failure at the inputs it names, else under the form. */
  const showFailure = ({ fields, message, remoteText }: ApiError): void => {
    const problems = Object.fromEntries(fields.map((field) => [inputFor(field.field), field.message]));
    batch(() => {
      errors.set(problems);
      if (Object.keys(problems).some(inAdvanced)) advancedOpen.set(true);
      result.set(fields.length > 0 ? null : inSheet({ tone: "danger", message, remoteText }));
    });
  };
  const starts = (what: "test" | "models" | "save"): boolean => {
    if (busy() !== null) return false;
    batch(() => {
      busy.set(what);
      result.set(null);
      errors.set({});
    });
    return true;
  };
  const newest = createNewest();
  /** Asks the endpoint for something, and shows what comes back while the form still asks the same. */
  const ask = async <T>(what: "test" | "models", question: () => Promise<T>, arrived: (answer: T) => void): Promise<void> => {
    if (!starts(what)) return;
    const done = (show: () => void): void =>
      batch(() => {
        busy.set(null);
        show();
      });
    await newest(
      question,
      (answer) => done(() => arrived(answer)),
      (error) => done(() => showFailure(error)),
    );
  };
  /** Gives up on an answer that is on its way, as it would be about something else than the form holds now. */
  const dropAnswer = (): void => {
    if (busy() === null || busy() === "save") return;
    newest.drop();
    busy.set(null);
  };
  let closed = false;
  cleanup(() => (closed = true));

  return {
    isNew: provider === null,
    hasKey: () => provider?.keySource === "stored" && !removeKey(),
    presets: (): ProviderPreset[] => presets() ?? [],
    picked,
    service,
    /** Whether there is enough to show more than the choice of a service. */
    started: (): boolean => (provider === null ? picked() !== null : presets() !== undefined),
    asksForKey,
    advancedOpen,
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
      const before = picked();
      dropAnswer();
      batch(() => {
        picked.set(next);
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
      if (ASKED_WITH.includes(field)) dropAnswer();
      if (result() !== null) result.set(null);
      if (field in errors()) {
        errors.set(Object.fromEntries(Object.entries(errors()).filter(([key]) => key !== field)));
      }
    },
    test: () =>
      ask("test", () => request("providers/test", { id: provider?.id, draft: draft() }), (answer) => {
        warning.set(answer.warning);
        result.set(inSheet(testMessage(answer)));
        // The model that answered is a good one to start with.
        if (answer.ok && !defaultModel()) defaultModel.set(answer.model);
      }),
    fetch: () =>
      ask("models", () => request("providers/models", { id: provider?.id, draft: draft() }), ({ models: found }) => {
        if (found.length > 0) models.set(found);
        const text = `${counted(found.length, "model", "models")} found.`;
        result.set(
          found.length > 0
            ? { tone: "success", message: text }
            : { tone: "warning", message: "The endpoint lists no models. Type a name." },
        );
      }),
    save: async (): Promise<void> => {
      if (!starts("save")) return;
      try {
        const saved = await (provider
          ? request("providers/update", { id: provider.id, ...draft() })
          : request("providers/create", draft()));
        await refreshProviders();
        if (!closed) onSaved(saved);
      } catch (reason) {
        showFailure(normalizeError(reason));
      } finally {
        busy.set(null);
      }
    },
  };
}

export type EndpointForm = ReturnType<typeof createEndpointForm>;
