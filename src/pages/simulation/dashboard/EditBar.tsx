import { keymap, signal, Text, View } from "nsh";
import { Redo2, Undo2 } from "nsh-icon-lucide";
import { Button, captionText, Dialog, IconButton } from "../../../ui";
import { canRedo, canUndo, editing, redo, resetLayout, setEditing, stepByKey, undo } from "./layout-store";

/** Undo and Redo by key, bound while there is something to take back. */
function bindUndo(undoing: () => void, redoing: () => void): void {
  keymap.bind("mod+z", undoing, { when: "notEditing" });
  keymap.bind("shift+mod+z", redoing, { when: "notEditing" });
}

/** The keys that take back a change made from a widget's menu, where no bar has a button for it. */
export function UndoKeys() {
  bindUndo(() => stepByKey("undo"), () => stepByKey("redo"));
  return <></>;
}

/** The keys of edit mode, bound while it is on. */
function EditKeys(props: { enabled: () => boolean }) {
  const when = (act: () => void) => () => {
    if (props.enabled()) act();
  };
  bindUndo(when(undo), when(redo));
  keymap.bind("escape", when(() => setEditing(false)), { when: "notEditing" });
  return <></>;
}

/** What ends or takes back an arrangement. It lies over the page's scrolling part, so that it is in view from anywhere. */
export function EditBar(props: { onShowGallery: () => void }) {
  // Undo ends with edit mode, so a reset cannot always be taken back, and Return does not do it.
  const resetting = signal(false);
  return (
    <If when={editing()}>
      <View testID="edit-bar" class="flex-row items-center gap-2 border-b border-border px-6 py-2">
        <EditKeys enabled={() => !resetting()} />
        <Text class={`${captionText} min-w-0 flex-1 text-muted-foreground`}>
          Drag to move. Changes apply to every simulation.
        </Text>
        <IconButton icon={Undo2} label="Undo" shortcut="mod+z" disabled={!canUndo()} onPress={undo} />
        <IconButton icon={Redo2} label="Redo" shortcut="shift+mod+z" disabled={!canRedo()} onPress={redo} />
        <Button label="Reset to default…" onPress={() => resetting.set(true)} />
        <Button label="Add widget" testID="show-gallery" onPress={() => props.onShowGallery()} />
        {/* Editing begins here, so that Return ends it again. The button that began it is gone. */}
        <Button ref={(done) => setTimeout(() => done.focus(), 0)} label="Done" look="primary" onPress={() => setEditing(false)} />
        <Dialog
          open={resetting()}
          onClose={() => resetting.set(false)}
          title="Reset the widgets?"
          message="Your arrangement is replaced in every simulation. Undo works until you press Done."
          action="Reset"
          cautious
          onAction={() => {
            resetting.set(false);
            resetLayout();
          }}
        />
      </View>
    </If>
  );
}
