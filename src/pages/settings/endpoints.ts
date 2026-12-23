import type { ErrorReason, Provider, ProviderPreset, ProviderTestResult } from "../../api/types";
import { decimal, type NoticeTone, whole } from "../../ui";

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

/** The outcome of a connection test. */
export function testMessage({ ok, latencyMs, model, error, errorReason, remoteText }: ProviderTestResult): EndpointResult {
  if (!ok) return { tone: "danger", message: error ?? "The endpoint did not reply.", remoteText, reason: errorReason };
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
