import { View } from "nsh";
import { Plus, X } from "nsh-icon-lucide";
import { Button, controlHeight, FieldLabel, FieldMessage, type Focusable, focusInPlace, grown, IconButton, Input } from "../../ui";
import type { EndpointForm, HeaderRow } from "./endpoint-form";

/** What is sent along with every request, for the few services that ask for it. */
export function Headers(props: { form: EndpointForm }) {
  const { form } = props;
  const names = new Map<number, Focusable>();
  let addButton: Focusable | undefined;
  /** Takes a header out and gives the keyboard focus to the one in its place, or to the button that adds one. */
  const remove = (at: number) => {
    const rest = form.headers().filter((_, index) => index !== at);
    form.headers.set(rest);
    form.touch("headers");
    focusInPlace(names, { left: rest.map((header) => header.id), at, otherwise: addButton });
  };
  return (
    <View class="gap-2">
      <FieldLabel label="Extra headers" />
      <Each of={form.headers()} key={(header) => header.id}>
        {(header, index) => {
          const change = (next: Partial<HeaderRow>) => {
            form.headers.set(form.headers().map((one) => (one.id === header().id ? { ...one, ...next } : one)));
            form.touch("headers");
          };
          return (
            <View class="flex-row items-start gap-2">
              <View style={{ width: grown(160) }}>
                <Input
                  ref={(field) => void names.set(header().id, field)}
                  literal
                  hideLabel
                  label={`Name of header ${index() + 1}`}
                  placeholder="X-Title"
                  value={header().name}
                  onSubmit={() => void form.save()}
                  onChange={(next) => change({ name: next })}
                />
              </View>
              <View class="min-w-0 flex-1">
                <Input
                  literal
                  masked
                  hideLabel
                  label={`Value of header ${index() + 1}`}
                  placeholder={header().kept ? "Saved. Leave empty to keep it." : "Value"}
                  value={header().value}
                  onSubmit={() => void form.save()}
                  onChange={(value) => change({ value })}
                />
              </View>
              <View class="justify-center" style={{ height: controlHeight() }}>
                <IconButton icon={X} label={`Remove header ${index() + 1}`} onPress={() => remove(index())} />
              </View>
            </View>
          );
        }}
      </Each>
      <FieldMessage error={form.errors().headers} hint="Sent with every request. Stored with your keys." />
      <View class="flex-row">
        <Button
          ref={(button) => {
            addButton = button;
          }}
          label="Add header"
          look="quiet"
          flush="start"
          icon={Plus}
          onPress={() => form.headers.set([...form.headers(), form.headerRow()])}
        />
      </View>
    </View>
  );
}
