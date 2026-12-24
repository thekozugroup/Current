import { View } from "nsh";
import type { ProviderKind } from "../../api/types";
import { Button, FieldLabel, FieldMessage, type Focusable, Input, type Option, SegmentedControl } from "../../ui";
import { edit, type EndpointForm } from "./endpoint-form";
import { kindNames } from "./endpoints";

const kinds: Option<ProviderKind>[] = [
  { value: "openai", label: kindNames.openai },
  { value: "anthropic", label: kindNames.anthropic },
];

/** Asks whether what is saved for one address may go to the new one, which can be one without encryption. */
function SendSaved(props: { form: EndpointForm; onSent: () => void }) {
  const { form } = props;
  return (
    <If when={form.heldBack()}>
      {(held) => (
        <View class="flex-row">
          <Button
            label={`Send saved ${held().thing} ${held().open ? "without encryption" : "there"}`}
            spokenLabel={`Send saved ${held().thing} to ${held().host}${held().open ? " without encryption" : ""}`}
            testID="endpoint-send-saved"
            onPress={() => {
              form.sendSaved();
              props.onSent();
            }}
          />
        </View>
      )}
    </If>
  );
}

/** Where the endpoint is and how it is spoken to, which a known service answers by itself. */
export function Address(props: { form: EndpointForm; input?: (field: Focusable) => void }) {
  const { form } = props;
  let field: Focusable | undefined;
  const addressHint = () => `Leave out ${form.kind() === "anthropic" ? "/v1/messages" : "/chat/completions"}.`;
  return (
    <>
      <View class="gap-1.5">
        <FieldLabel label="API format" />
        <SegmentedControl
          label="API format"
          options={kinds}
          value={form.kind()}
          onChange={(kind) => {
            form.kind.set(kind);
            form.touch("kind");
          }}
        />
        <FieldMessage error={form.errors().kind} />
      </View>
      <View class="gap-2">
        <Input
          literal
          label="Base URL"
          testID="endpoint-url"
          ref={(own) => {
            field = own;
            props.input?.(own);
          }}
          placeholder="https://api.example.com/v1"
          hint={form.service() === null ? addressHint() : undefined}
          spokenHint={addressHint()}
          error={form.errors().baseUrl}
          value={form.baseUrl()}
          onSubmit={() => void form.save()}
          onChange={edit(form, "baseUrl", form.baseUrl.set)}
        />
        {/* The button is gone once it is pressed. */}
        <SendSaved form={form} onSent={() => field?.focus()} />
      </View>
    </>
  );
}
