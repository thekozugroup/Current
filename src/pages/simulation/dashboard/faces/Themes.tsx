import { View } from "nsh";
import type { ThemeResult } from "../../../../api/types";
import { bandOf, shareAndCount } from "../../../../viz/format";
import { counted } from "../../../../ui";
import { leanNames } from "../../../../viz/marks";
import { planRows } from "../../../../viz/share-rows";
import { reasonFor } from "../../words/run";
import { CAPTION_LINE, type FaceProps, Foot, Nothing, READING_LINE, type ShareItem, ShareList, textOf } from "../parts";
import { QuoteLines } from "../QuoteLines";

const SHOWN = { medium: 3, large: 6 };
const QUOTE_LINES = 3;
/** The quote under a large list, with the line that says who said it. */
const QUOTE = QUOTE_LINES * READING_LINE + 4 + CAPTION_LINE;
const FOOT = CAPTION_LINE + 6;
const PART_GAP = 12;

const itemOf = ({ title, authors }: ThemeResult): ShareItem => ({
  name: title,
  share: authors.share,
  value: shareAndCount(authors),
});
const leaningItemOf = (theme: ThemeResult): ShareItem =>
  theme.lean === null ? itemOf(theme) : { ...itemOf(theme), mark: { position: bandOf(theme.lean), label: leanNames[bandOf(theme.lean)] } };

export function ThemesFace(props: FaceProps) {
  const items = () => props.results.themes.items;
  const large = () => props.widget.size === "large";
  const quote = () => items()[0]?.quotes[0];
  const shown = () => items().slice(0, large() ? SHOWN.large : SHOWN.medium).map(large() ? leaningItemOf : itemOf);
  const plan = () =>
    planRows(shown().map(textOf), props.room.width, props.room.height - FOOT - (large() && quote() ? QUOTE + PART_GAP : 0), {
      bars: true,
      restElsewhere: true,
    });
  const rest = () => items().length - plan().forms.length;
  const about = () => {
    const leaning = large() && items().some(({ lean }) => lean !== null) ? ", and their lean" : "";
    return `Share of people who posted${leaning}${rest() > 0 ? `, ${counted(rest(), "more theme", "more themes")}` : ""}`;
  };
  return (
    <If when={items().length > 0} else={<Nothing>{reasonFor("themes", props.simulation, props.results)}</Nothing>}>
      <If
        when={large()}
        else={
          <View class="flex-1 justify-between">
            <ShareList items={shown()} plan={plan()} restElsewhere />
            <Foot>{about()}</Foot>
          </View>
        }
      >
        <View class="flex-1 justify-between">
          <View class="gap-1.5">
            <ShareList items={shown()} plan={plan()} restElsewhere />
            <Foot>{about()}</Foot>
          </View>
          <If when={quote()}>
            {(said) => <QuoteLines text={said().text} by={said().agentName} stance={said().stance} detail={items()[0].title} lines={QUOTE_LINES} />}
          </If>
        </View>
      </If>
    </If>
  );
}
