import { Scroll, signal, Text, View } from "nsh";
import type { Estimate } from "../../api/types";
import { Button, Notice } from "../../ui";
import type { Setup } from "./setup";

const whole = new Intl.NumberFormat("en-US");

/** Token counts are rough, so they are shown to two digits: 310,000 rather than 308,412. */
function rough(tokens: number): string {
  if (tokens <= 0) return "0";
  const step = 10 ** Math.max(0, Math.floor(Math.log10(tokens)) - 1);
  return whole.format(Math.round(tokens / step) * step);
}

const cost = ({ calls, promptTokens, completionTokens }: Estimate): string =>
  `About ${whole.format(calls)} model calls and ${rough(promptTokens + completionTokens)} tokens`;

/** The bar under the form: what a run will take, what to know before it, and saving and running. */
export function FormFooter(props: { setup: Setup; onSave: () => void; onRun: () => void }) {
  const { setup } = props;
  const all = signal(false);
  const warnings = () => setup.estimate()?.warnings ?? [];
  const shown = () => (all() ? warnings() : warnings().slice(0, 1));
  const problems = () => setup.errorCount();
  const line = () => {
    const estimate = setup.estimate();
    return estimate ? cost(estimate) : "Working out what a run will take…";
  };
  return (
    <View role="region" accessibilityLabel="Estimate and actions" class="border-t border-border bg-background">
      <View class="mx-auto w-[688px] max-w-full gap-2 px-6 py-3">
        <If when={warnings().length > 0 && problems() === 0}>
          <Scroll class="max-h-[104px]">
            <View class="gap-1.5">
              <Each of={shown()}>{(warning) => <Notice tone="warning" message={warning()} />}</Each>
            </View>
          </Scroll>
          <If when={warnings().length > 1}>
            <View class="pl-3">
              <Button
                look="quiet"
                label={all() ? "Show fewer" : `Show ${warnings().length - 1} more`}
                onPress={() => all.set(!all())}
              />
            </View>
          </If>
        </If>
        <View class="min-h-8 flex-row items-center gap-3">
          <View class="min-w-0 flex-1">
            <If
              when={problems() > 0}
              else={
                <Text testID="setup-estimate" class="text-sm tabular-nums text-muted-foreground">
                  {line()}
                </Text>
              }
            >
              <Notice
                live
                tone="danger"
                message={problems() === 1 ? "1 field needs your attention" : `${problems()} fields need your attention`}
              />
            </If>
          </View>
          <If when={setup.justSaved() && !setup.dirty()}>
            <Text accessibilityLiveRegion="polite" class="text-sm text-subtle-foreground">
              Draft saved
            </Text>
          </If>
          <Button size="large" label="Save draft" disabled={setup.busy() !== null} onPress={() => props.onSave()} />
          <Button
            size="large"
            look="primary"
            label={setup.busy() === "run" ? "Starting…" : "Run"}
            testID="setup-run"
            disabled={setup.busy() !== null}
            onPress={() => props.onRun()}
          />
        </View>
      </View>
    </View>
  );
}
