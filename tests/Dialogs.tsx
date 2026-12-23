/** The shared dialog and menu in the forms no page of the setup side uses, for `setup/dialogs.test.tsx`. */
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Button, Dialog, Input, Menu } from "../src/ui";

type Shown = "plain" | "alternative" | "destructive" | "cautious" | "field" | "disabled" | "late" | "sheet";
const names: Shown[] = ["plain", "alternative", "destructive", "cautious", "field", "disabled", "late", "sheet"];

function Dialogs() {
  const shown = signal<Shown | null>(null);
  const log = signal<string[]>([]);
  const text = signal("");
  const compact = signal(true);
  const ready = signal(false);
  const says = (what: string) => () => {
    log.set([...log(), what]);
    shown.set(null);
  };
  const open = (name: Shown) => {
    shown.set(name);
    if (name === "late") setTimeout(() => ready.set(true), 2500);
  };
  const lines = Array.from({ length: 60 }, (_, index) => index + 1);
  const common = { onClose: says("closed"), onAction: says("acted"), action: "Go on" };
  return (
    <View class="flex-1 gap-2 bg-background p-6">
      <View class="flex-row gap-2">
        <Each of={names}>{(name) => <Button label={`Open ${name()}`} onPress={() => open(name())} />}</Each>
      </View>
      <Text>{`Log: ${log().join(", ")}`}</Text>
      <View class="flex-row">
        <Menu
          trigger={<Button label="Show menu" onPress={() => {}} />}
          entries={[
            { label: "Compact", checked: compact(), onSelect: () => compact.set(!compact()) },
            { label: "Legend", checked: false, onSelect: () => {} },
            { label: "Export…", onSelect: () => {} },
            { label: "Size", submenu: [{ label: "Large", onSelect: () => {} }] },
          ]}
        />
      </View>
      <Dialog {...common} open={shown() === "plain"} title="Plain" />
      <Dialog
        {...common}
        open={shown() === "alternative"}
        title="Alternative"
        testID="alternative"
        message="It has a third button."
        alternative={{ label: "Another way", onPress: says("other") }}
      />
      <Dialog {...common} open={shown() === "destructive"} title="Destructive" destructive />
      <Dialog {...common} open={shown() === "cautious"} title="Cautious" cautious />
      <Dialog {...common} open={shown() === "field"} title="Field" hasField>
        <Input label="Name" value={text()} onChange={text.set} onSubmit={says("submitted")} autoFocus />
      </Dialog>
      <Dialog {...common} open={shown() === "disabled"} title="Disabled" actionDisabled />
      <Dialog {...common} open={shown() === "late"} title="Late" actionDisabled={!ready()} />
      <Dialog
        {...common}
        open={shown() === "sheet"}
        title="Sheet"
        size="wide"
        cancel={null}
        action="Done"
        testID="sheet"
      >
        <Each of={lines}>{(line) => <Text class="text-sm text-foreground">{`Line ${line()}`}</Text>}</Each>
      </Dialog>
    </View>
  );
}

mount(() => <Window id="main">{() => <Dialogs />}</Window>);
