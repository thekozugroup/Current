import { resource, signal, Text, View } from "nsh";
import { Plus, Trash2 } from "nsh-icon-lucide";
import { normalizeError, request } from "../../api/client";
import type { Provider, ProviderPreset } from "../../api/types";
import { reportError } from "../../state/library";
import { addEndpoint, editEndpoint, providers, providersError, providersState, refreshProviders } from "../../state/providers";
import { Button, captionText, Dialog, IconButton, Notice } from "../../ui";
import { type EndpointResult, hostOf, keyState, kindName, serviceAt, testMessage, WHAT_AN_ENDPOINT_IS } from "./endpoints";

function EndpointRow(props: { provider: Provider; presets: ProviderPreset[] | undefined; first: boolean; onDelete: () => void }) {
  const testing = signal(false);
  const result = signal<EndpointResult | null>(null);
  const test = async (): Promise<void> => {
    testing.set(true);
    result.set(null);
    try {
      result.set(testMessage(await request("providers/test", { id: props.provider.id })));
    } catch (reason) {
      const { message, remoteText } = normalizeError(reason);
      result.set({ tone: "danger", message, remoteText });
    } finally {
      testing.set(false);
    }
  };
  /** A known service's address says how it is spoken to. Any other endpoint's does not. */
  const facts = () =>
    [
      ...(props.presets && serviceAt(props.presets, props.provider.baseUrl) === null ? [kindName(props.provider)] : []),
      hostOf(props.provider.baseUrl),
      props.provider.defaultModel || "No default model",
    ].join(" · ");
  return (
    <View
      role="group"
      accessibilityLabel={props.provider.name}
      class={`gap-2 py-3 ${props.first ? "" : "border-t border-border"}`}
    >
      <View class="flex-row items-center gap-4">
        <View class="min-w-0 flex-1 gap-1">
          <Text class="text-sm font-medium text-foreground" style={{ numberOfLines: 1 }}>
            {props.provider.name}
          </Text>
          <Text class={`${captionText} text-muted-foreground`} style={{ numberOfLines: 2 }}>
            {facts()}
          </Text>
          <Text class={`${captionText} text-subtle-foreground`}>{keyState(props.provider)}</Text>
        </View>
        <View class="flex-row items-center gap-2">
          <Button label={testing() ? "Testing…" : "Test"} disabled={testing()} onPress={() => void test()} />
          <Button label="Edit" onPress={() => editEndpoint(props.provider, () => result.set(null))} />
          <IconButton icon={Trash2} label={`Delete ${props.provider.name}`} onPress={() => props.onDelete()} />
        </View>
      </View>
      <If when={result()}>{(shown) => <Notice live tone={shown().tone} message={shown().message} remoteText={shown().remoteText} />}</If>
      <If when={props.provider.warning}>{(warning) => <Notice tone="warning" message={warning()} />}</If>
    </View>
  );
}

/** The endpoints simulations can run on. */
export function EndpointsSettings() {
  void refreshProviders();
  const answer = resource(() => request("providers/presets"));
  /** The known services, or `undefined` while they are read. */
  const presets = () => (answer.error() ? [] : answer());
  const removing = signal<Provider | null>(null);
  const remove = async (): Promise<void> => {
    const provider = removing();
    removing.set(null);
    if (!provider) return;
    try {
      await request("providers/delete", { id: provider.id });
    } catch (reason) {
      reportError(normalizeError(reason));
    }
    await refreshProviders();
  };
  return (
    <View class="gap-4">
      <Text class="text-sm leading-5 text-muted-foreground">{WHAT_AN_ENDPOINT_IS}</Text>
      <If when={providersState() === "failed"}>
        <Notice tone="danger" message={providersError()?.message ?? "Your endpoints could not be read."}>
          <Button label="Try again" onPress={() => void refreshProviders()} />
        </Notice>
      </If>
      <If when={providersState() === "ready" && providers().length === 0}>
        <Text class="text-sm text-foreground">No endpoints yet. Add one to run a simulation.</Text>
      </If>
      <If when={providers().length > 0}>
        <View role="list" accessibilityLabel="Endpoints" class="border-y border-border">
          <Each of={providers()} key={(provider) => provider.id}>
            {(provider, index) => (
              <EndpointRow provider={provider()} presets={presets()} first={index() === 0} onDelete={() => removing.set(provider())} />
            )}
          </Each>
        </View>
      </If>
      <View class="flex-row">
        <Button
          label="Add endpoint…"
          icon={Plus}
          look={providers().length === 0 ? "primary" : "secondary"}
          onPress={() => addEndpoint()}
        />
      </View>
      <Dialog
        open={removing() !== null}
        onClose={() => removing.set(null)}
        title={`Delete “${removing()?.name ?? ""}”?`}
        message="Its saved key is deleted too. Drafts that use it need another endpoint."
        action="Delete endpoint"
        destructive
        onAction={() => void remove()}
      />
    </View>
  );
}
