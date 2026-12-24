/** Two pages of which the second gives its field the focus `late` milliseconds after it is shown. For `kit.test.ts`. */
import { mount, signal, Storage, View } from "nsh";
import { PagePart } from "../src/pages/PagePart";
import { PageView } from "../src/shell/PageView";
import { Button, Input } from "../src/ui";

function Second(props: { late: number }) {
  const text = signal("");
  return <Input label="Field" value={text()} onChange={text.set} ref={(field) => setTimeout(() => field.focus(), props.late)} />;
}

const late: number = JSON.parse((await Storage.getItem("late")) ?? "0");

mount(() => {
  const second = signal(false);
  return (
    <View class="flex-1 bg-background p-8">
      <PageView label="Page">
        <If when={second()} else={<PagePart><Button label="Go on" onPress={() => second.set(true)} /></PagePart>}>
          <PagePart><Second late={late} /></PagePart>
        </If>
      </PageView>
    </View>
  );
});
