import { keymap, Scroll, Text, View, windowSize, type JSX, type ScrollRef, type ViewRef } from "nsh";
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

/** How far an arrow key scrolls, in points, and which part of the view a page key does. As the systems have it. */
const LINE = 40;
const PAGE = 0.875;

/**
 * The part of a sheet that scrolls. Its keys work while a button under it has the focus, wherever the pointer is: the
 * systems scroll only what is around the focus or under the pointer.
 */
function SheetScroll(props: { children?: JSX.Element }) {
  let scroll: ScrollRef | undefined;
  let offset = 0;
  let shown = 0;
  let whole = 0;
  const to = (y: number, animated = true) => scroll?.scrollTo({ y: Math.max(0, Math.min(y, whole - shown)), animated });
  keymap.bind(
    { down: () => to(offset + LINE, false), up: () => to(offset - LINE, false) },
    { when: "notEditing", repeat: true },
  );
  keymap.bind(
    { pagedown: () => to(offset + shown * PAGE), pageup: () => to(offset - shown * PAGE), home: () => to(0), end: () => to(whole) },
    { when: "notEditing" },
  );
  return (
    <Scroll
      ref={(view: ScrollRef) => (scroll = view)}
      onScroll={({ offset: { y } }) => (offset = y)}
      onLayout={({ bounds }) => (shown = bounds.size.height)}
      class="shrink"
    >
      <View onLayout={({ bounds }) => (whole = bounds.size.height)} class="gap-4 px-5 pb-5">{props.children}</View>
    </Scroll>
  );
}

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
        <SheetScroll>{props.children}</SheetScroll>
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

/** The frame of every dialog and sheet: a panel over the dimmed window. */
export function Panel(props: {
  open: boolean;
  onClose: () => void;
  /** What screen readers call it. */
  label: string;
  description?: string;
  role?: "dialog" | "alertdialog";
  autoFocus?: boolean;
  /** Set when a press outside would lose something, so that it does not close the panel. */
  stays?: boolean;
  /** Its size, unless `width` says how wide it is, in points. */
  class?: string;
  width?: number;
  children?: JSX.Element;
}) {
  return (
    <BaseDialog
      open={props.open}
      onOpenChange={({ open }) => {
        if (!open) props.onClose();
      }}
      closeOnBackdropPress={!props.stays}
      animation="fade"
      autoFocus={props.autoFocus}
      role={props.role ?? "dialog"}
      accessibilityLabel={props.label}
      accessibilityDescription={props.description}
      backdropClass="bg-backdrop"
      backdropTestID="backdrop"
      class={`m-auto max-w-[92%] rounded-(--radius-sheet) border border-border bg-popover shadow-xl ${props.class ?? ""}`}
      style={props.width === undefined ? undefined : { width: props.width }}
    >
      <Surface.Provider value="popover">{props.children}</Surface.Provider>
    </BaseDialog>
  );
}

/**
 * A panel over the dimmed window for one short task. Escape and a press outside close it. Return runs the
 * action, unless that would lose something for good: then Cancel has the focus, and Return presses that.
 */
export function Dialog(props: DialogProps) {
  return (
    <Panel
      open={props.open}
      onClose={() => props.onClose()}
      label={props.title}
      description={props.message}
      role={cancels(props) ? "alertdialog" : "dialog"}
      autoFocus={props.hasField === true}
      class={props.size === "wide" ? "w-[760px]" : "w-[400px]"}
    >
      <Content {...props} />
    </Panel>
  );
}
