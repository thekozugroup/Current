import type { Provider, ProviderTestResult } from "../../api/types";
import type { NoticeTone } from "../../ui";

/** The outcome of a connection test in one line. */
export function testMessage({ ok, latencyMs, model, error }: ProviderTestResult): { tone: NoticeTone; message: string } {
  if (!ok) return { tone: "danger", message: error ?? "The endpoint did not reply." };
  const time = latencyMs < 1000 ? `${latencyMs} ms` : `${(latencyMs / 1000).toFixed(1)} s`;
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
