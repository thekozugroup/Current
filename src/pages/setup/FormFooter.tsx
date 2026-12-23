import { Text, View, windowSize } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { CircleAlert, CircleCheck } from "nsh-icon-lucide";
import type { Estimate } from "../../api/types";
import { addEndpoint, providers, providersState } from "../../state/providers";
import { Button, Column, focusRing, Icon, Notice, whole } from "../../ui";
import { isLocal } from "../settings/endpoints";
import type { Setup } from "./setup";

/** Token counts are rough, so they are shown to two digits: 310,000 rather than 308,412. */
function rough(tokens: number): string {
  if (tokens <= 0) return "0";
  const step = 10 ** Math.max(0, Math.floor(Math.log10(tokens)) - 1);
  return whole(Math.round(tokens / step) * step);
}

/** What a run takes, and how far unclear answers, which are asked for again, can push it. */
function cost({ calls, maxCalls, promptTokens, completionTokens }: Estimate): string {
  const most = maxCalls > calls ? `–${whole(maxCalls)}` : "";
  return `About ${whole(calls)}${most} model calls and ${rough(promptTokens + completionTokens)} tokens`;
}

/** The most warnings at once. The rest are counted, and take a place as these are dealt with. */
const MOST_WARNINGS = 3;
/** The window height under which the form needs the room more than a second warning does. */
const SHORT_WINDOW = 640;

function Warnings(props: { warnings: string[] }) {
  const short = () => windowSize().height < SHORT_WINDOW;
  const shown = () => props.warnings.slice(0, short() ? 1 : MOST_WARNINGS);
  const more = () => props.warnings.length - shown().length;
  return (
    <View class="gap-1">
      <Each of={shown()}>
        {(warning, index) => (
          <Notice tone="warning" message={warning()}>
            <If when={more() > 0 && index() === shown().length - 1}>
              <Text class="text-sm text-subtle-foreground">{`and ${whole(more())} more`}</Text>
            </If>
          </Notice>
        )}
      </Each>
    </View>
  );
}

/** How many inputs have a problem, and the way to the first of them. */
function Problems(props: { count: number; onPress: () => void }) {
  return (
    <BaseButton
      accessibilityHint="Goes to the first one"
      testID="setup-problems"
      onPress={() => props.onPress()}
      class={`group min-h-6 max-w-full flex-row items-center gap-2 self-start rounded-(--radius-tick) ${focusRing}`}
    >
      <Icon icon={CircleAlert} class="text-destructive" />
      <Text accessibilityLiveRegion="polite" class="text-sm text-destructive group-hover:underline">
        {props.count === 1 ? "1 field needs your attention" : `${whole(props.count)} fields need your attention`}
      </Text>
    </BaseButton>
  );
}

/** The bar under the form: what a run will take, what to know before it, and saving and running. */
export function FormFooter(props: { setup: Setup; onSave: () => void; onRun: () => void }) {
  const { setup } = props;
  const warnings = () => setup.estimate()?.warnings ?? [];
  const problems = () => setup.errorCount();
  const unconnected = () => providersState() === "ready" && providers().length === 0;
  /** Whether someone else runs the endpoint, who may ask money for its answers. */
  const charged = () => {
    const provider = setup.provider();
    return provider !== null && !isLocal(provider.baseUrl);
  };
  const line = () => {
    const estimate = setup.estimate();
    if (estimate) return cost(estimate);
    return setup.estimateFailed()
      ? "No estimate available. You can still run."
      : "Estimating…";
  };
  return (
    <View
      role="region"
      accessibilityLabel="Estimate and actions"
      testID="setup-footer"
      class="border-t border-border bg-background"
    >
      <Column class="gap-2 py-3">
        <If when={warnings().length > 0 && problems() === 0}>
          <Warnings warnings={warnings()} />
        </If>
        <View class="min-h-8 flex-row items-center gap-3">
          <View class="min-w-0 flex-1">
            <If when={problems() > 0}>
              <Problems count={problems()} onPress={setup.showFirstProblem} />
            </If>
            <If when={problems() === 0 && unconnected()}>
              <View class="flex-row">
                <Button
                  size="large"
                  label="Add endpoint…"
                  onPress={() => addEndpoint((provider) => setup.chooseProvider(provider.id))}
                />
              </View>
            </If>
            <If when={problems() === 0 && !unconnected()}>
              <Text testID="setup-estimate" class="text-sm tabular-nums text-muted-foreground">
                {line()}
              </Text>
              <If when={charged()}>
                <Text class="text-xs text-subtle-foreground">Your service may charge for these.</Text>
              </If>
            </If>
          </View>
          <If when={setup.justSaved() && !setup.dirty()}>
            <View testID="setup-saved" class="flex-row items-center gap-1.5">
              <Icon icon={CircleCheck} testID="setup-saved-mark" class="text-success" />
              <Text accessibilityLiveRegion="polite" class="text-sm text-muted-foreground">
                Draft saved
              </Text>
            </View>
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
      </Column>
    </View>
  );
}
