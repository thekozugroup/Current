import type { Provider, ProviderTestResult } from "../../api/types";
import { decimal, type NoticeTone, whole } from "../../ui";

/** What a request to an endpoint came to, to show in a `Notice`. */
export interface EndpointResult {
  tone: NoticeTone;
  message: string;
  /** The endpoint's own words about a failure. */
  remoteText?: string | null;
}

/** The one explanation of an endpoint, wherever there is none yet to show. */
export const WHAT_AN_ENDPOINT_IS =
  "An endpoint is the address of a model that plays the people in a simulation: a service such as OpenAI or Anthropic, or a server on your own machine such as Ollama.";
/** The same in one line, for the first page. */
export const ENDPOINT_IN_SHORT = "An endpoint is the address of a model that plays the people.";

/** The outcome of a connection test. */
export function testMessage({ ok, latencyMs, model, error, remoteText }: ProviderTestResult): EndpointResult {
  if (!ok) return { tone: "danger", message: error ?? "The endpoint did not reply.", remoteText };
  const time = latencyMs < 1000 ? `${whole(latencyMs)} ms` : `${decimal(latencyMs / 1000, 1)} s`;
  return { tone: "success", message: `${model} replied in ${time}.` };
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
