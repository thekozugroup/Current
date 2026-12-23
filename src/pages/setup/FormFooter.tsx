import { Text, View, windowSize } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { CircleAlert, CircleCheck } from "nsh-icon-lucide";
import { shortcuts } from "../../shell/shortcuts";
import { addEndpoint, providers, providersState } from "../../state/providers";
import { Button, captionText, Column, focusRing, Icon, Notice, whole } from "../../ui";
import { CHARGE_NOTE, costText, mayCharge } from "./cost";
import type { Uses } from "./setup";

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
export function FormFooter(props: { setup: Uses<"draft" | "problems" | "estimate" | "models" | "saving">; onSave: () => void; onRun: () => void }) {
  const { setup } = props;
  const warnings = () => setup.estimate.now()?.warnings ?? [];
  const problems = () => setup.problems.count();
  const unconnected = () => providersState() === "ready" && providers().length === 0;
  const line = () => {
    const estimate = setup.estimate.now();
    if (estimate) return costText(estimate);
    return setup.estimate.failed()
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
              <Problems count={problems()} onPress={setup.problems.showFirst} />
            </If>
            <If when={problems() === 0 && unconnected()}>
              <View class="flex-row">
                <Button
                  size="large"
                  label="Add endpoint…"
                  onPress={() => addEndpoint((provider) => setup.models.chooseProvider(provider.id))}
                />
              </View>
            </If>
            <If when={problems() === 0 && !unconnected()}>
              <Text testID="setup-estimate" class="text-sm tabular-nums text-muted-foreground">
                {line()}
              </Text>
              <If when={mayCharge(setup.draft.provider())}>
                <Text class={`${captionText} text-subtle-foreground`}>{CHARGE_NOTE}</Text>
              </If>
            </If>
          </View>
          <If when={setup.saving.isSaved()}>
            <View testID="setup-saved" class="flex-row items-center gap-1.5">
              <Icon icon={CircleCheck} testID="setup-saved-mark" class="text-success" />
              <Text accessibilityLiveRegion="polite" class="text-sm text-muted-foreground">
                Draft saved
              </Text>
            </View>
          </If>
          <Button size="large" label={setup.saving.asCopy() ? "Save as copy" : "Save draft"} shortcut={shortcuts.save} disabled={setup.saving.busy() !== null} onPress={() => props.onSave()} />
          <Button
            size="large"
            look="primary"
            label={setup.saving.busy() === "run" ? "Starting…" : "Run"}
            testID="setup-run"
            shortcut={shortcuts.run}
            disabled={setup.saving.busy() !== null}
            onPress={() => props.onRun()}
          />
        </View>
      </Column>
    </View>
  );
}
