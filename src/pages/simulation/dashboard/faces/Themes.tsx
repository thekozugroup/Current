import { View } from "nsh";
import type { Band, ThemeResult } from "../../../../api/types";
import { bandOf } from "../../../../viz/format";
import { percent } from "../../../../ui";
import { wantedHeight } from "../../../../viz/share-rows";
import { type FaceProps, Foot, Nothing, type ShareItem, ShareList } from "../parts";
import { QuoteLines } from "../QuoteLines";
import { reasonFor } from "../readings";

const leans: Record<Band, string> = { support: "Leans support", neutral: "Mixed", oppose: "Leans oppose" };
const SHOWN = { medium: 3, large: 6 };
/** The quote under a large list: three lines of 20 points and one that says who said it. */
const QUOTE = 79;
const FOOT = 21;
const PART_GAP = 12;

const itemOf = ({ title, authors }: ThemeResult): ShareItem => ({
  name: title,
  share: authors.share,
  value: `${percent(authors.share)} \u00b7 ${authors.count}`,
});
const leaningItemOf = (theme: ThemeResult): ShareItem =>
  theme.lean === null ? itemOf(theme) : { ...itemOf(theme), mark: { position: bandOf(theme.lean), label: leans[bandOf(theme.lean)] } };

export function ThemesFace(props: FaceProps) {
  const items = () => props.results.themes.items;
  const large = () => props.widget.size === "large";
  const quote = () => items()[0]?.quotes[0];
  const rest = () => items().length - SHOWN.medium;
  const height = () => Math.min(wantedHeight(Math.min(items().length, SHOWN.large)), props.room.height - FOOT - (quote() ? QUOTE + PART_GAP : 0));
  return (
    <If when={items().length > 0} else={<Nothing>{reasonFor("themes", props.simulation, props.results)}</Nothing>}>
      <If
        when={large()}
        else={
          <View class="flex-1 justify-between">
            <ShareList width={props.room.width} height={props.room.height - FOOT} items={items().slice(0, SHOWN.medium).map(itemOf)} />
            <Foot>{rest() > 0 ? `Share of the people who posted, ${rest()} more themes` : "Share of the people who posted"}</Foot>
          </View>
        }
      >
        <View class="flex-1 justify-between">
          <View class="gap-1.5">
            <ShareList width={props.room.width} height={height()} items={items().slice(0, SHOWN.large).map(leaningItemOf)} />
            <Foot>{items().every(({ lean }) => lean === null) ? "Share of the people who posted" : "Share of the people who posted, and how they lean"}</Foot>
          </View>
          <If when={!!quote()}>
            <QuoteLines text={quote()!.text} by={quote()!.agentName} stance={quote()!.stance} detail={items()[0].title} lines={3} />
          </If>
        </View>
      </If>
    </If>
  );
}
