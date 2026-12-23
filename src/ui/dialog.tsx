import { Text, View, type JSX } from "nsh";
import { Dialog as BaseDialog } from "nsh/base";
import { Button } from "./button";

/** A panel over the dimmed window for one short task. Escape and a press outside close it. */
export function Dialog(props: {
  open: boolean;
  onClose: () => void;
  title: string;
  message?: string;
  /** The action that ends the task. */
  action: string;
  onAction: () => void;
  actionDisabled?: boolean;
  /** Set when the action removes something: the action is drawn as destructive. */
  destructive?: boolean;
  /** What the button that changes nothing says. */
  cancel?: string;
  /** A second way to go on, apart from the other two, such as leaving without saving. */
  alternative?: { label: string; onPress: () => void };
  children?: JSX.Element;
}) {
  return (
    <BaseDialog
      open={props.open}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      animation="fade"
      role={props.destructive ? "alertdialog" : "dialog"}
      accessibilityLabel={props.title}
      accessibilityDescription={props.message}
      backdropClass="bg-backdrop"
      class="m-auto w-[400px] gap-4 rounded-(--radius-sheet) border border-border bg-popover p-5 shadow-xl"
    >
      <View class="gap-1.5">
        <Text class="text-sm font-semibold text-foreground">{props.title}</Text>
        <If when={!!props.message}>
          <Text class="text-sm text-muted-foreground">{props.message}</Text>
        </If>
      </View>
      {props.children}
      <View class="flex-row justify-end gap-2">
        <If when={props.alternative}>
          {(other) => (
            <View class="flex-1">
              <Button label={other().label} onPress={() => other().onPress()} />
            </View>
          )}
        </If>
        <Button label={props.cancel ?? "Cancel"} onPress={() => props.onClose()} />
        <Button
          label={props.action}
          look={props.destructive ? "destructive" : "primary"}
          disabled={props.actionDisabled}
          onPress={() => props.onAction()}
        />
      </View>
    </BaseDialog>
  );
}
