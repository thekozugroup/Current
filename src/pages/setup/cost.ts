import type { Estimate, Provider } from "../../api/types";
import { whole } from "../../ui";
import { isLocal } from "../settings/endpoints";

/** Token counts are rough, so they are shown to two digits: 310,000 rather than 308,412. */
function rough(tokens: number): string {
  if (tokens <= 0) return "0";
  const step = 10 ** Math.max(0, Math.floor(Math.log10(tokens)) - 1);
  return whole(Math.round(tokens / step) * step);
}

/** How many calls a run takes, and how far unclear answers, which are asked for again, can push it. */
export function callsText({ calls, maxCalls }: Pick<Estimate, "calls" | "maxCalls">): string {
  const most = maxCalls > calls ? `–${whole(maxCalls)}` : "";
  return `About ${whole(calls)}${most} model calls`;
}
/** The same with the tokens. */
export const costText = (estimate: Estimate): string =>
  `${callsText(estimate)} and ${rough(estimate.promptTokens + estimate.completionTokens)} tokens`;

/** Whether someone else runs the endpoint, who may ask money for its answers. */
export const mayCharge = (provider: Pick<Provider, "baseUrl"> | null | undefined): boolean => !!provider && !isLocal(provider.baseUrl);
export const CHARGE_NOTE = "Your service may charge for these.";
