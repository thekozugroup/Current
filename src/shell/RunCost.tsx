import { resource, Text } from "nsh";
import { request } from "../api/client";
import { callsText, CHARGE_NOTE, mayCharge } from "../pages/setup/cost";
import { providers, refreshProviders } from "../state/providers";

/** What running a saved simulation takes, for a place that starts it without its setup in view. */
export function RunCost(props: { simulationId: string }) {
  void refreshProviders();
  const found = resource(
    () => props.simulationId,
    async (id) => {
      const [estimate, { config }] = await Promise.all([
        request("simulations/estimate", { id }),
        request("simulations/get", { id }),
      ]);
      return { estimate, providerId: config.providerId };
    },
  );
  const text = (): string => {
    if (found.error()) return "No estimate available.";
    const now = found();
    if (!now) return "Estimating…";
    const charged = mayCharge(providers().find((one) => one.id === now.providerId));
    return `${callsText(now.estimate)}.${charged ? ` ${CHARGE_NOTE}` : ""}`;
  };
  return <Text accessibilityLiveRegion="polite" class="text-sm tabular-nums text-muted-foreground">{text()}</Text>;
}
