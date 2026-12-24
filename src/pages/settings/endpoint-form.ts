import { batch, cleanup, computed, resource, signal } from "nsh";
import { type ApiError, normalizeError, request } from "../../api/client";
import type { HeldBack, Provider, ProviderDraft, ProviderKind, ProviderPreset, ProviderProbe, ProviderTestResult } from "../../api/types";
import { type EndpointResult, fromHere, testMessage } from "../../endpoints/testing";
import { foundText } from "../../endpoints/words";
import { createNewest } from "../../state/answers";
import { refreshProviders, testEndpoint } from "../../state/providers";
import { serviceAt } from "./endpoints";

/** What the core shows for a header value it keeps secret, and takes to mean "as it was". */
const HIDDEN = "[hidden]";
const DEFAULT_TIMEOUT = 120;
/** What of a saved endpoint is held back from another place, as the button that allows it says. */
const HELD: Record<HeldBack, string> = { key: "key", headers: "headers", both: "key and headers" };

/** How the core marks a place that is reached without encryption. */
const OPEN = /^http:\/\//;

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

/** Tests an endpoint. One that passes without a model says which it has, to choose one of. */
async function testAndList(probe: ProviderProbe): Promise<ProviderTestResult & { found: string[] }> {
  const answer = await testEndpoint(probe);
  if (!answer.ok || answer.model) return { ...answer, found: [] };
  // The test has passed whatever comes of this.
  const { models } = await request("providers/models", probe).catch(() => ({ models: [] }));
  return { ...answer, found: models };
}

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
  /** A refusal to send what the core has saved to another place, with the request to ask again once that is allowed. */
  const heldBack = signal<{ host: string; thing: string; again: () => void } | null>(null);
  /** The place that may get it, as the core named it. The core takes this for that place only. */
  let sendKeyTo: string | undefined;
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

  const inSheet = (result: EndpointResult): EndpointResult => ({
    ...result,
    message: fromHere(result, {
      key: asksForKey() ? "Check the key above" : "Check the key under Advanced",
      timeout: "Raise the timeout under Advanced or pick a faster model",
    }),
  });

  /** Shows a failure at the inputs it names, else under the form. `again` repeats the request. */
  const showFailure = ({ fields, message, remoteText, reason, host, heldBack: what }: ApiError, again: () => void): void => {
    const problems = Object.fromEntries(fields.map((field) => [inputFor(field.field), field.message]));
    batch(() => {
      errors.set(problems);
      heldBack.set(host !== null && what !== null ? { host, thing: HELD[what], again } : null);
      if (Object.keys(problems).some(inAdvanced)) advancedOpen.set(true);
      result.set(fields.length > 0 ? null : inSheet({ tone: "danger", message, remoteText, reason }));
    });
  };
  const starts = (what: "test" | "models" | "save"): boolean => {
    if (busy() !== null) return false;
    batch(() => {
      busy.set(what);
      result.set(null);
      errors.set({});
      heldBack.set(null);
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
      (error) => done(() => showFailure(error, () => void ask(what, question, arrived))),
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
  const save = async (): Promise<void> => {
    if (!starts("save")) return;
    try {
      const saved = await (provider
        ? request("providers/update", { id: provider.id, ...draft(), sendKeyTo })
        : request("providers/create", draft()));
      await refreshProviders();
      if (!closed) onSaved(saved);
    } catch (reason) {
      showFailure(normalizeError(reason), () => void save());
    } finally {
      busy.set(null);
    }
  };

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
    /** What was saved for another place, and the one that would get it, or `null` when nothing is held back. */
    heldBack: (): { host: string; thing: string; /** Others on the way could read it. */ open: boolean } | null => {
      const held = heldBack();
      return held && { host: held.host.replace(OPEN, ""), thing: held.thing, open: OPEN.test(held.host) };
    },
    /** Allows that, and asks again for what was refused. */
    sendSaved: (): void => {
      const held = heldBack();
      if (held === null) return;
      sendKeyTo = held.host;
      held.again();
    },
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
      // A key or header values of its own answer what the refusal says at the base URL.
      const answered = heldBack() !== null && ASKED_WITH.includes(field) ? [field, "baseUrl"] : [field];
      if (answered.includes("baseUrl")) heldBack.set(null);
      if (answered.some((one) => one in errors())) {
        errors.set(Object.fromEntries(Object.entries(errors()).filter(([key]) => !answered.includes(key))));
      }
    },
    test: () =>
      ask("test", () => testAndList({ id: provider?.id, draft: draft(), sendKeyTo }), ({ found, ...answer }) => {
        warning.set(answer.warning);
        if (found.length > 0) models.set(found);
        result.set(inSheet(testMessage(answer, "Now choose a default model")));
      }),
    fetch: () =>
      ask("models", () => request("providers/models", { id: provider?.id, draft: draft(), sendKeyTo }), ({ models: found, warning: minded }) => {
        if (found.length > 0) models.set(found);
        warning.set(minded ?? null);
        result.set({ tone: found.length > 0 ? "success" : "warning", message: foundText(found.length, !!defaultModel()) });
      }),
    save,
  };
}

export type EndpointForm = ReturnType<typeof createEndpointForm>;

/** Sets a value and drops what was said about it. */
export const edit = (form: EndpointForm, field: string, set: (value: string) => void) => (value: string) => {
  set(value);
  form.touch(field);
};
