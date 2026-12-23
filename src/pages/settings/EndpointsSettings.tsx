import { signal, Text, View } from "nsh";
import { Plus, Trash2 } from "nsh-icon-lucide";
import { normalizeError, request } from "../../api/client";
import type { Provider } from "../../api/types";
import { reportError } from "../../state/library";
import { addEndpoint, editEndpoint, providers, providersError, providersState, refreshProviders } from "../../state/providers";
import { Button, Dialog, IconButton, Notice, type NoticeTone } from "../../ui";
import { hostOf, keyState, kindName, testMessage } from "./endpoints";

function EndpointRow(props: { provider: Provider; first: boolean; onDelete: () => void }) {
  const testing = signal(false);
  const result = signal<{ tone: NoticeTone; message: string } | null>(null);
  const test = async (): Promise<void> => {
    testing.set(true);
    result.set(null);
    try {
      result.set(testMessage(await request("providers/test", { id: props.provider.id })));
    } catch (reason) {
      result.set({ tone: "danger", message: normalizeError(reason).message });
    } finally {
      testing.set(false);
    }
  };
  const facts = () =>
    [kindName(props.provider), hostOf(props.provider.baseUrl), props.provider.defaultModel || "No default model"].join(" · ");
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
          <Text class="text-[12px] leading-[15px] text-muted-foreground" style={{ numberOfLines: 2 }}>
            {facts()}
          </Text>
          <Text class="text-[12px] leading-[15px] text-subtle-foreground">{keyState(props.provider)}</Text>
        </View>
        <View class="flex-row items-center gap-1">
          <Button label={testing() ? "Testing…" : "Test"} disabled={testing()} onPress={() => void test()} />
          <Button label="Edit" onPress={() => editEndpoint(props.provider, () => result.set(null))} />
          <IconButton icon={Trash2} label={`Delete ${props.provider.name}`} onPress={() => props.onDelete()} />
        </View>
      </View>
      <If when={result()}>{(shown) => <Notice live tone={shown().tone} message={shown().message} />}</If>
      <If when={props.provider.warning}>{(warning) => <Notice tone="warning" message={warning()} />}</If>
    </View>
  );
}

/** The endpoints simulations can run on. */
export function EndpointsSettings() {
  void refreshProviders();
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
      <Text class="text-sm leading-5 text-muted-foreground">
        An endpoint is the address of a model that plays the people in a simulation: a service such as OpenAI or
        Anthropic, or a server on your own machine such as Ollama.
      </Text>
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
              <EndpointRow provider={provider()} first={index() === 0} onDelete={() => removing.set(provider())} />
            )}
          </Each>
        </View>
      </If>
      <Button
        label="Add endpoint…"
        icon={Plus}
        look={providers().length === 0 ? "primary" : "secondary"}
        onPress={() => addEndpoint()}
      />
      <Dialog
        open={removing() !== null}
        onClose={() => removing.set(null)}
        title={`Delete “${removing()?.name ?? ""}”?`}
        message="Its saved key is deleted too. Results of past runs stay. Drafts that use it need another endpoint."
        action="Delete endpoint"
        destructive
        onAction={() => void remove()}
      />
    </View>
  );
}
