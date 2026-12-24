import type { Provider, ProviderKind, ProviderPreset } from "../../api/types";

/** Where an endpoint's key comes from, in the words of the list. */
export function keyState({ keySource, apiKeyEnv }: Provider): string {
  if (keySource === "stored") return "Key saved";
  if (keySource === "env") return `Key from $${apiKeyEnv}`;
  return apiKeyEnv ? `No key, $${apiKeyEnv} is not set` : "No key";
}

/** How an endpoint is spoken to, as the form and the list call it. */
export const kindNames: Record<ProviderKind, string> = { openai: "OpenAI-compatible", anthropic: "Anthropic" };

/** Whether two addresses are the same, whatever slash they end in. */
const sameUrl = (a: string, b: string): boolean => a.trim().replace(/\/+$/, "") === b.trim().replace(/\/+$/, "");

/** The known service at an address, or `null` for an endpoint of the person's own. */
export const serviceAt = (presets: ProviderPreset[], baseUrl: string): ProviderPreset | null =>
  presets.find((one) => one.id !== "custom" && sameUrl(one.baseUrl, baseUrl)) ?? null;
