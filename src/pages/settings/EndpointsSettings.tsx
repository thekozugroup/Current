import { computed, resource, signal, Text, View, type ViewRef } from "nsh";
import { Plus, Trash2 } from "nsh-icon-lucide";
import { normalizeError, request } from "../../api/client";
import type { Provider, ProviderPreset } from "../../api/types";
import { EndpointsUnread } from "../../endpoints/EndpointsUnread";
import { createEndpointTest } from "../../endpoints/testing";
import { gapsOf, hostOf, WHAT_AN_ENDPOINT_IS } from "../../endpoints/words";
import { reportError } from "../../state/library";
import { addEndpoint, editEndpoint, noProviders, providers, refreshProviders } from "../../state/providers";
import { Button, captionText, Dialog, focusInPlace, IconButton, Notice } from "../../ui";
import { keyState, kindNames, serviceAt } from "./endpoints";

/** By when the dialog has closed and the system has moved the focus on from it, in milliseconds. */
const DIALOG_CLOSED_AFTER = 250;

/** What deleting an endpoint takes along. */
function deletionMessage(provider: Provider | null): string {
  return provider?.keySource === "stored"
    ? "Its saved key is deleted too, and drafts that use it need another endpoint. This cannot be undone."
    : "Drafts that use it need another endpoint. This cannot be undone.";
}

interface EndpointRowProps {
  provider: Provider;
  presets: ProviderPreset[] | undefined;
  first: boolean;
  editRef: (button: ViewRef) => void;
  onDelete: () => void;
}

function EndpointRow(props: EndpointRowProps) {
  const test = createEndpointTest("Choose Edit… to set a default model");
  /** A known service's address says how it is spoken to. Any other endpoint's does not. */
  const facts = () =>
    [
      ...(props.presets && serviceAt(props.presets, props.provider.baseUrl) === null ? [kindNames[props.provider.kind]] : []),
      hostOf(props.provider.baseUrl),
      ...(props.provider.defaultModel ? [props.provider.defaultModel] : []),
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
          <Text class={`${captionText} text-subtle-foreground`}>{[keyState(props.provider), ...gapsOf(props.provider, test.result() !== null)].join(" · ")}</Text>
        </View>
        <View class="flex-row items-center gap-2">
          <Button label={test.running() ? "Testing…" : "Test"} disabled={test.running()} onPress={() => void test.run({ id: props.provider.id })} />
          <Button ref={(button) => props.editRef(button)} label="Edit…" onPress={() => editEndpoint(props.provider, test.forget)} />
          <IconButton icon={Trash2} label={`Delete ${props.provider.name}`} onPress={() => props.onDelete()} />
        </View>
      </View>
      <If when={test.result()}>{(shown) => <Notice live tone={shown().tone} message={shown().message} remoteText={shown().remoteText} />}</If>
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
  /** The endpoint to delete, which stays while the dialog fades out. */
  let lastRemoving: Provider | null = null;
  const shown = computed(() => (lastRemoving = removing() ?? lastRemoving));
  const editButtons = new Map<string, ViewRef>();
  let addButton: ViewRef | undefined;
  /** Gives the keyboard focus to the endpoint in the place of one that is gone, else to the button that adds one. */
  const focusAt = (at: number): void =>
    focusInPlace(editButtons, { left: providers().map(({ id }) => id), at, otherwise: addButton, after: DIALOG_CLOSED_AFTER });
  const remove = async (): Promise<void> => {
    const provider = removing();
    removing.set(null);
    if (!provider) return;
    const at = providers().findIndex((one) => one.id === provider.id);
    try {
      await request("providers/delete", { id: provider.id });
    } catch (reason) {
      reportError(normalizeError(reason));
    }
    await refreshProviders();
    if (!providers().some((one) => one.id === provider.id)) focusAt(at);
  };
  return (
    <View class="gap-4">
      <Text class="text-sm leading-5 text-muted-foreground">{WHAT_AN_ENDPOINT_IS}</Text>
      <EndpointsUnread focusNext={() => addButton?.focus()} />
      <If when={noProviders()}>
        <Text class="text-sm text-foreground">No endpoints yet. Add one to run a simulation.</Text>
      </If>
      <If when={providers().length > 0}>
        <View role="list" accessibilityLabel="Endpoints" class="border-y border-border">
          <Each of={providers()} key={(provider) => provider.id}>
            {(provider, index) => (
              <EndpointRow
                provider={provider()}
                presets={presets()}
                first={index() === 0}
                editRef={(button) => void editButtons.set(provider().id, button)}
                onDelete={() => removing.set(provider())}
              />
            )}
          </Each>
        </View>
      </If>
      <View class="flex-row">
        <Button
          ref={(button) => (addButton = button)}
          label="Add endpoint…"
          icon={Plus}
          look={providers().length === 0 ? "primary" : "secondary"}
          onPress={() => addEndpoint()}
        />
      </View>
      <Dialog
        open={removing() !== null}
        onClose={() => removing.set(null)}
        title={`Delete “${shown()?.name ?? ""}”?`}
        message={deletionMessage(shown())}
        action="Delete endpoint"
        destructive
        onAction={() => void remove()}
      />
    </View>
  );
}
