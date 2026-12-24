import { View } from "nsh";
import { Button, type Focusable, Input, WebLink } from "../../ui";
import { edit, type EndpointForm } from "./endpoint-form";

/** The key an endpoint is asked with. One that is saved is never shown, only replaced or removed. */
export function ApiKey(props: { form: EndpointForm; input?: (field: Focusable) => void }) {
  const { form } = props;
  let field: Focusable | undefined;
  return (
    <View class="gap-2">
      <Input
        literal
        masked
        label={form.asksForKey() ? "API key" : "API key (optional)"}
        testID="endpoint-key"
        ref={(own) => {
          field = own;
          props.input?.(own);
        }}
        placeholder={form.hasKey() ? "Saved. Leave empty to keep it." : ""}
        hint={
          form.removeKey()
            ? "The saved key is removed when you save."
            : "Kept in a file on this computer that only you can read."
        }
        error={form.errors().apiKey}
        value={form.apiKey()}
        onSubmit={() => void form.save()}
        onChange={edit(form, "apiKey", form.apiKey.set)}
      />
      <If when={form.asksForKey() ? form.picked()?.url : undefined}>
        {(url) => <WebLink label={`Get a key from ${form.picked()?.name}`} url={url()} />}
      </If>
      <If when={form.hasKey() && !form.apiKey()}>
        <View class="flex-row">
          <Button
            label="Remove saved key"
            onPress={() => {
              form.removeKey.set(true);
              form.touch("apiKey");
              // The button is gone.
              field?.focus();
            }}
          />
        </View>
      </If>
    </View>
  );
}
