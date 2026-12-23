import { keymap, Scroll, Text, View, windowSize, type JSX, type ViewRef } from "nsh";
import { Dialog as BaseDialog } from "nsh/base";
import { Button } from "./button";
import { Surface } from "./styles";

interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  message?: string;
  /** The action that ends the task. */
  action: string;
  onAction: () => void;
  actionDisabled?: boolean;
  /** Set when the action removes something: it is drawn as destructive, and Return cancels. */
  destructive?: boolean;
  /** Set when every way on loses something, if less than `destructive` says: the button that changes nothing is the filled one, and Return presses it. */
  cautious?: boolean;
  /** What the button that changes nothing says, or `null` for a sheet with only its action, such as "Done". */
  cancel?: string | null;
  /** A second way to go on, apart from the other two, such as leaving without saving. */
  alternative?: { label: string; onPress: () => void };
  /** `wide` keeps the title and the buttons in place and scrolls what is between them. */
  size?: "regular" | "wide";
  /** Set when a field among the children takes the focus as the dialog opens, so that the action does not. */
  hasField?: boolean;
  /** Its buttons are `<testID>-alternative`, `<testID>-cancel` and `<testID>-action`. */
  testID?: string;
  children?: JSX.Element;
}

/** The title of a sheet or a dialog: one size for all of them, above every heading inside. */
export function DialogTitle(props: { children: string }) {
  return (
    <Text role="header" class="text-lg font-semibold text-foreground">
      {props.children}
    </Text>
  );
}

/** Whether Return and the focus belong to Cancel, as whatever else the dialog offers cannot be undone. */
const cancels = (props: DialogProps): boolean => (props.destructive || props.cautious) === true;

/** Made each time the dialog opens, so that the focus and the keys belong to that opening. */
function Content(props: DialogProps) {
  const wide = props.size === "wide";
  const act = () => {
    if (!props.actionDisabled) props.onAction();
  };
  // A focused button takes Return itself. This is Return while nothing in the dialog has the focus.
  keymap.bind("enter", () => (cancels(props) ? props.onClose() : act()), { when: "notEditing" });
  // Escape is the dialog's while it is open, before anything the page under it does with the key.
  keymap.bind("escape", () => props.onClose(), { when: "notEditing" });

  /** Focuses what Return should press, once it is in the window. */
  const focusFirst = (which: "action" | "cancel") => (button: ViewRef) => {
    const first = cancels(props) && props.cancel !== null ? "cancel" : "action";
    if (which === first && !props.hasField) queueMicrotask(() => button.focus());
  };
  const buttonId = (which: "alternative" | "cancel" | "action") => (props.testID === undefined ? undefined : `${props.testID}-${which}`);
  return (
    <View
      testID={props.testID}
      class={wide ? "min-h-0 shrink" : "gap-4 p-5"}
      style={wide ? { maxHeight: Math.min(720, windowSize().height - 64) } : undefined}
    >
      <View class={`gap-1.5 ${wide ? "px-5 pb-3 pt-5" : ""}`}>
        <DialogTitle>{props.title}</DialogTitle>
        <If when={!!props.message}>
          <Text class="text-sm text-muted-foreground">{props.message}</Text>
        </If>
      </View>
      {wide ? (
        <Scroll class="shrink">
          <View class="gap-4 px-5 pb-5">{props.children}</View>
        </Scroll>
      ) : (
        props.children
      )}
      <View class={`flex-row items-center justify-end gap-2 ${wide ? "border-t border-border px-5 py-3" : ""}`}>
        <If when={props.alternative}>
          {(other) => (
            <View class="flex-1 items-start">
              <Button testID={buttonId("alternative")} label={other().label} onPress={() => other().onPress()} />
            </View>
          )}
        </If>
        <If when={props.cancel !== null}>
          <Button
            ref={focusFirst("cancel")}
            testID={buttonId("cancel")}
            label={props.cancel ?? "Cancel"}
            look={props.cautious && !props.destructive ? "primary" : "secondary"}
            onPress={() => props.onClose()}
          />
        </If>
        <Button
          ref={focusFirst("action")}
          testID={buttonId("action")}
          label={props.action}
          look={props.destructive ? "destructive" : props.cautious ? "secondary" : "primary"}
          disabled={props.actionDisabled}
          onPress={act}
        />
      </View>
    </View>
  );
}

/**
 * A panel over the dimmed window for one short task. Escape and a press outside close it. Return runs the
 * action, unless that would lose something for good: then Cancel has the focus, and Return presses that.
 */
export function Dialog(props: DialogProps) {
  const wide = props.size === "wide";
  return (
    <BaseDialog
      open={props.open}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      animation="fade"
      autoFocus={props.hasField === true}
      role={cancels(props) ? "alertdialog" : "dialog"}
      accessibilityLabel={props.title}
      accessibilityDescription={props.message}
      backdropClass="bg-backdrop"
      class={`m-auto rounded-(--radius-sheet) border border-border bg-popover shadow-xl ${wide ? "w-[760px] max-w-[92%]" : "w-[400px]"}`}
    >
      <Surface.Provider value="popover">
        <Content {...props} />
      </Surface.Provider>
    </BaseDialog>
  );
}
