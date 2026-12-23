import type { ErrorReason, Provider, ProviderPreset, ProviderStep, ProviderTestResult } from "../../api/types";
import { counted, decimal, type NoticeTone, whole } from "../../ui";

/** What a request to an endpoint came to, to show in a `Notice`. */
export interface EndpointResult {
  tone: NoticeTone;
  message: string;
  /** The endpoint's own words about a failure. */
  remoteText?: string | null;
  /** What exactly went wrong, where that asks for a change to the endpoint. */
  reason?: ErrorReason | null;
}

/** What an endpoint is, with examples, for the settings. */
export const WHAT_AN_ENDPOINT_IS =
  "An endpoint connects Current to the AI that plays the people: a service such as OpenAI, or a server on this computer such as Ollama.";
/** The same in one line, wherever there is no endpoint yet. */
export const ENDPOINT_IN_SHORT = "An endpoint connects Current to the AI that plays the people.";

/**
 * What a test without a model says about the key, by whether the endpoint checked it. `null` means that there is none.
 * An unchecked key leaves the endpoint untested, so it says what settles that.
 */
function keyMessage(keyChecked: boolean | null, next: string): EndpointResult {
  if (keyChecked === null) return { tone: "success", message: `The endpoint replied without a key. ${next}.` };
  return keyChecked
    ? { tone: "success", message: `The endpoint accepted the key. ${next}.` }
    : { tone: "warning", message: `The endpoint replied, but did not check the key. ${next}, then test again.` };
}

/** The outcome of a connection test. `next` is what to do after one without a model, without a full stop. */
export function testMessage(
  { ok, latencyMs, model, keyChecked, error, errorReason, remoteText }: ProviderTestResult,
  next: string,
): EndpointResult {
  if (!ok) return { tone: "danger", message: error ?? "The endpoint did not reply.", remoteText, reason: errorReason };
  if (!model) return keyMessage(keyChecked ?? null, next);
  const time = latencyMs < 1000 ? `${whole(latencyMs)} ms` : `${decimal(latencyMs / 1000, 1)} s`;
  return { tone: "success", message: `${model} replied in ${time}.` };
}

/** What in an endpoint's setup its failure asks to change, and how the core words that. */
const REMEDIES = { key: "Check the key in Settings", timeout: "Raise the timeout in Settings" };
type Remedy = keyof typeof REMEDIES;
/** The change a failure asks for. */
const remedyFor = ({ reason }: EndpointResult): Remedy | null =>
  reason === "key_rejected" ? "key" : reason === "timeout" ? "timeout" : null;

/** The core sends the person to Settings to put a failure right. In Settings, `steps` say what to do from there. */
export function fromHere(result: EndpointResult, steps: Record<Remedy, string>): EndpointResult {
  const remedy = remedyFor(result);
  return remedy ? { ...result, message: result.message.replace(REMEDIES[remedy], steps[remedy]) } : result;
}

/** Where an endpoint's key comes from, in the words of the list. */
export function keyState({ keySource, apiKeyEnv }: Provider): string {
  if (keySource === "stored") return "Key saved";
  if (keySource === "env") return `Key from $${apiKeyEnv}`;
  return apiKeyEnv ? `No key, $${apiKeyEnv} is not set` : "No key";
}

const GAPS: Record<ProviderStep, string> = { test: "Not tested yet", model: "No default model" };

/** Whether only a test with a model is sure to check the key, as some endpoints list their models to anyone. */
const needsModelToTest = ({ missing, keySource }: Pick<Provider, "missing" | "keySource">): boolean =>
  keySource !== "none" && !!missing?.includes("test") && missing.includes("model");

/** What is still to do before an endpoint is sure to work, in the words of the list. It can be saved without. */
export const gapsOf = (provider: Pick<Provider, "missing" | "keySource">): string[] =>
  needsModelToTest(provider) ? ["Choose a model to test the key"] : (provider.missing ?? []).map((step) => GAPS[step]);

/** What the setup says of an endpoint that is not tested, or `undefined` for one that is. */
export function untestedHint(provider: Pick<Provider, "missing" | "keySource">): string | undefined {
  if (needsModelToTest(provider)) return "Choose a model in Settings to test the key.";
  return provider.missing?.includes("test") ? `${GAPS.test}. Test it in Settings.` : undefined;
}

/** How many models an endpoint has, and what to do with them while none is `chosen`. */
export const foundText = (count: number, chosen: boolean): string =>
  count === 0
    ? "The endpoint lists no models. Type a name."
    : `${counted(count, "model", "models")} found.${chosen ? "" : " Choose one."}`;

/** The part of a base URL that says who answers: the host, and the port where it has one. */
export const hostOf = (baseUrl: string): string => /^[a-z]+:\/\/([^/]+)/i.exec(baseUrl)?.[1] ?? baseUrl;

export const kindName = (provider: Pick<Provider, "kind">): string =>
  provider.kind === "anthropic" ? "Anthropic" : "OpenAI-compatible";

/** Whether the endpoint runs on this computer, so that nobody charges for its answers. */
export const isLocal = (baseUrl: string): boolean =>
  /^(localhost|127(\.\d{1,3}){3}|\[::1\])$/i.test(hostOf(baseUrl).replace(/:\d+$/, ""));

/** Whether two addresses are the same, whatever slash they end in. */
const sameUrl = (a: string, b: string): boolean => a.trim().replace(/\/+$/, "") === b.trim().replace(/\/+$/, "");

/** The known service at an address, or `null` for an endpoint of the person's own. */
export const serviceAt = (presets: ProviderPreset[], baseUrl: string): ProviderPreset | null =>
  presets.find((one) => one.id !== "custom" && sameUrl(one.baseUrl, baseUrl)) ?? null;
