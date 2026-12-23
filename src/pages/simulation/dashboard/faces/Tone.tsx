import { View } from "nsh";
import { emotionNames } from "../../../../viz/format";
import { percent } from "../../../../ui";
import { type FaceProps, Foot, ShareList } from "../parts";
import { asOf, tonesOf } from "../readings";

export function ToneFace(props: FaceProps) {
  const items = () =>
    tonesOf(props.results).slice(0, 5).map(({ emotion, share }) => ({ name: emotionNames[emotion], share: share.share, value: `${percent(share.share)} · ${share.count}` }));
  const now = () => asOf(props.simulation, props.results);
  return (
    <View class="flex-1 justify-between">
      <ShareList items={items()} width={props.room.width} height={props.room.height - (now() ? 20 : 0)} />
      <If when={now() !== null}>
        <Foot>{now()!}</Foot>
      </If>
    </View>
  );
}

