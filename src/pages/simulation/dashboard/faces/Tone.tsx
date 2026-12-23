import { View } from "nsh";
import { shareAndCount } from "../../../../ui";
import { emotionNames } from "../../../../viz/format";
import { ifLeftOut, LeftOutLine } from "../../../../viz/LeftOut";
import { planRows } from "../../../../viz/share-rows";
import { tonesOf } from "../../words/moods";
import { asOf } from "../../words/run";
import { captionLine, type FaceProps, FigureFace, Foot, FOOT_GAP, ShareList, textOf } from "../parts";

export function ToneFace(props: FaceProps) {
  const items = () =>
    tonesOf(props.results).slice(0, 5).map(({ emotion, share }) => ({ name: emotionNames[emotion], share: share.share, value: shareAndCount(share) }));
  const now = () => asOf(props.simulation, props.results);
  const missing = () => ifLeftOut(props.results.sentiment.emotionResponses);
  const lines = () => (now() ? 1 : 0) + (missing() ? 1 : 0);
  return (
    <If
      when={items().length > 0}
      else={<FigureFace widget={props.widget} simulation={props.simulation} results={props.results} drop={props.drop} width={props.room.width} />}
    >
      <View class="flex-1 justify-between">
        <ShareList items={items()} plan={planRows(items().map(textOf), props.room.width, props.room.height - (lines() > 0 ? lines() * captionLine() + FOOT_GAP : 0))} />
        <View>
          <LeftOutLine responses={missing()} form="parts" />
          <If when={now()}>{(point) => <Foot>{point()}</Foot>}</If>
        </View>
      </View>
    </If>
  );
}

