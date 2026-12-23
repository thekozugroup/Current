import { Text, View } from "nsh";
import type { Simulation } from "../../../api/types";
import { providers } from "../../../state/providers";
import { statusNames, counted } from "../../../ui";
import { dayText, duration } from "../../../viz/format";
import { Cut } from "../../../viz/Cut";

/** Who was asked, how long, by which model and when. */
export function metaLine({ config, model, sample, status, startedAt, finishedAt }: Simulation): string {
  const parts = [counted(config.population.size, "simulated person", "simulated people"), counted(config.rounds, "round", "rounds")];
  if (sample) return [...parts, "Example data, written by hand"].join(" · ");
  const endpoint = providers().find((provider) => provider.id === config.providerId)?.name;
  const asked = [model || config.model, endpoint].filter(Boolean).join(" on ");
  if (asked) parts.push(asked);
  if (startedAt && finishedAt) {
    const took = duration(Date.parse(finishedAt) - Date.parse(startedAt));
    parts.push(`${status === "completed" ? "finished" : statusNames[status].toLowerCase()} ${dayText(finishedAt)}, ${took}`);
  }
  return parts.join(" · ");
}

export function Header(props: { simulation: Simulation }) {
  return (
    <View class="gap-1.5">
      <Cut role="header" class="max-w-[760px] select-text text-lg font-semibold text-foreground" lines={3}>
        {props.simulation.config.question}
      </Cut>
      <If when={props.simulation.proposition !== ""}>
        <Cut class="max-w-[760px] select-text text-sm text-muted-foreground" lines={2}>{`Statement: \u201c${props.simulation.proposition}\u201d`}</Cut>
      </If>
      <Text class="pt-0.5 text-xs text-subtle-foreground">{metaLine(props.simulation)}</Text>
    </View>
  );
}

/** The header's shape while the simulation is being read. */
export function HeaderSkeleton() {
  return (
    <View role="progressbar" accessibilityLabel="Reading the simulation" class="gap-3 pt-1">
      <View class="h-4 w-[420px] max-w-full rounded-(--radius-tick) bg-muted" />
      <View class="h-3 w-[320px] max-w-full rounded-(--radius-tick) bg-muted" />
      <View class="h-2.5 w-[220px] max-w-full rounded-(--radius-tick) bg-muted" />
    </View>
  );
}
