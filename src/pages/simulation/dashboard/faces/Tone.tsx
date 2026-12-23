import { View } from "nsh";
import { emotionNames } from "../../../../viz/format";
import { percent } from "../../../../ui";
import { planRows } from "../../../../viz/share-rows";
import { type FaceProps, Foot, ShareList, textOf } from "../parts";
import { asOf, tonesOf } from "../readings";

export function ToneFace(props: FaceProps) {
  const items = () =>
    tonesOf(props.results).slice(0, 5).map(({ emotion, share }) => ({ name: emotionNames[emotion], share: share.share, value: `${percent(share.share)} · ${share.count}` }));
  const now = () => asOf(props.simulation, props.results);
  return (
    <View class="flex-1 justify-between">
      <ShareList items={items()} plan={planRows(items().map(textOf), props.room.width, props.room.height - (now() ? 20 : 0))} />
      <If when={now() !== null}>
        <Foot>{now()!}</Foot>
      </If>
    </View>
  );
}

