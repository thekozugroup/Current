import { keymap, signal, Text, View } from "nsh";
import { Button, captionText, Dialog } from "../../../ui";
import { canRedo, canUndo, editing, redo, resetLayout, setEditing, undo } from "./layout-store";

/** The keys of edit mode, bound while it is on. */
function EditKeys(props: { enabled: () => boolean }) {
  const when = (act: () => void) => () => {
    if (props.enabled()) act();
  };
  keymap.bind("mod+z", when(undo), { when: "notEditing" });
  keymap.bind("shift+mod+z", when(redo), { when: "notEditing" });
  keymap.bind("escape", when(() => setEditing(false)), { when: "notEditing" });
  return <></>;
}

/** What ends or takes back an arrangement. It lies over the page's scrolling part, so that it is in view from anywhere. */
export function EditBar() {
  // Undo ends with edit mode, so a reset cannot always be taken back, and Return does not do it.
  const resetting = signal(false);
  return (
    <If when={editing()}>
      <View testID="edit-bar" class="flex-row items-center gap-2 border-b border-border px-6 py-2">
        <EditKeys enabled={() => !resetting()} />
        <Text class={`${captionText} min-w-0 flex-1 text-muted-foreground`}>
          Drag widgets to move them. The same arrangement is used for every simulation.
        </Text>
        <Button label="Undo" look="quiet" disabled={!canUndo()} onPress={undo} />
        <Button label="Redo" look="quiet" disabled={!canRedo()} onPress={redo} />
        <Button label="Reset to default" onPress={() => resetting.set(true)} />
        <Button label="Done" look="primary" onPress={() => setEditing(false)} />
        <Dialog
          open={resetting()}
          onClose={() => resetting.set(false)}
          title="Reset the widgets?"
          message="The current arrangement will be replaced by the default one, in every simulation. Undo brings it back until you are done editing."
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
