import { View } from "nsh";
import { emotionNames, shareAndCount } from "../../../../viz/format";
import { planRows } from "../../../../viz/share-rows";
import { tonesOf } from "../../words/moods";
import { asOf } from "../../words/run";
import { CAPTION_LINE, type FaceProps, Foot, ShareList, textOf } from "../parts";

const FOOT = CAPTION_LINE + 5;

export function ToneFace(props: FaceProps) {
  const items = () =>
    tonesOf(props.results).slice(0, 5).map(({ emotion, share }) => ({ name: emotionNames[emotion], share: share.share, value: shareAndCount(share) }));
  const now = () => asOf(props.simulation, props.results);
  return (
    <View class="flex-1 justify-between">
      <ShareList items={items()} plan={planRows(items().map(textOf), props.room.width, props.room.height - (now() ? FOOT : 0))} />
      <If when={now()}>{(point) => <Foot>{point()}</Foot>}</If>
    </View>
  );
}

