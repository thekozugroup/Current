import { View } from "nsh";
import type { ThemeResult } from "../../../../api/types";
import { bandOf } from "../../../../viz/format";
import { counted, shareAndCount } from "../../../../ui";
import { leanNames, unsureLean } from "../../../../viz/marks";
import { planHeight, planRows } from "../../../../viz/share-rows";
import { reasonFor } from "../../words/run";
import { captionLine, type FaceProps, Foot, FOOT_GAP, linesOf, Nothing, readingLine, type ShareItem, ShareList, textOf } from "../parts";
import { QuoteLines } from "../QuoteLines";

const SHOWN = { medium: 3, large: 6 };
const QUOTE_LINES = 3;
/** A quote of so many lines under a large list, with the line that says who said it. */
const quoteHeight = (lines = QUOTE_LINES): number => lines * readingLine() + 4 + captionLine();
const footHeight = (): number => captionLine() + FOOT_GAP;
const PART_GAP = 16;

const itemOf = ({ title, authors }: ThemeResult): ShareItem => ({
  name: title,
  share: authors.share,
  value: shareAndCount(authors),
});
function leaningItemOf(theme: ThemeResult): ShareItem {
  if (theme.lean === null) return itemOf(theme);
  const lean = bandOf(theme.lean);
  const mark: ShareItem["mark"] = theme.leanInDoubt ? { position: "unclear", label: `${leanNames[lean]}, ${unsureLean}` } : { position: lean, label: leanNames[lean] };
  return { ...itemOf(theme), mark };
}

export function ThemesFace(props: FaceProps) {
  const items = () => props.results.themes.items;
  const large = () => props.widget.size === "large";
  /** The first thing said about each theme. */
  const quotes = () => items().flatMap(({ title, quotes: [first] }) => (first ? [{ title, ...first }] : []));
  const shown = () => items().slice(0, large() ? SHOWN.large : SHOWN.medium).map(large() ? leaningItemOf : itemOf);
  const listRoom = () => props.room.height - footHeight();
  const plan = () =>
    planRows(shown().map(textOf), props.room.width, listRoom() - (large() && quotes().length > 0 ? quoteHeight() + PART_GAP : 0), {
      restElsewhere: true,
    });
  /** As many quotes as the list leaves room for. */
  const said = () => {
    let left = listRoom() - planHeight(plan(), { restElsewhere: true });
    return quotes().filter(({ text }, index) => {
      left -= quoteHeight(Math.min(QUOTE_LINES, linesOf(`“${text}”`, props.room.width))) + PART_GAP;
      return index === 0 || left >= 0;
    });
  };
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
          <View style={{ gap: FOOT_GAP }}>
            <ShareList items={shown()} plan={plan()} restElsewhere />
            <Foot>{about()}</Foot>
          </View>
          <View style={{ gap: PART_GAP }}>
            <Each of={said()} key={({ title }) => title}>
              {(one) => <QuoteLines text={one().text} by={one().agentName} stance={one().stance} detail={one().title} lines={QUOTE_LINES} />}
            </Each>
          </View>
        </View>
      </If>
    </If>
  );
}
