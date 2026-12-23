import { View } from "nsh";
import type { Band, ThemeResult } from "../../../../api/types";
import { bandOf } from "../../../../viz/format";
import { counted, percent } from "../../../../ui";
import { planRows } from "../../../../viz/share-rows";
import { type FaceProps, Foot, Nothing, type ShareItem, ShareList, textOf } from "../parts";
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
  const shown = () => items().slice(0, large() ? SHOWN.large : SHOWN.medium).map(large() ? leaningItemOf : itemOf);
  const plan = () =>
    planRows(shown().map(textOf), props.room.width, props.room.height - FOOT - (large() && quote() ? QUOTE + PART_GAP : 0), {
      bars: true,
      restElsewhere: true,
    });
  const rest = () => items().length - plan().forms.length;
  const about = () => {
    const leaning = large() && items().some(({ lean }) => lean !== null) ? ", and how they lean" : "";
    return `Share of the people who posted${leaning}${rest() > 0 ? `, ${counted(rest(), "more theme", "more themes")}` : ""}`;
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
          <If when={!!quote()}>
            <QuoteLines text={quote()!.text} by={quote()!.agentName} stance={quote()!.stance} detail={items()[0].title} lines={3} />
          </If>
        </View>
      </If>
    </If>
  );
}
