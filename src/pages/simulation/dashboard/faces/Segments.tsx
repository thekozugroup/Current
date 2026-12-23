import { Text, View } from "nsh";
import type { SegmentResult } from "../../../../api/types";
import { captionText, percent, signedPoints } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { isEmpty, nobodyAnswered, ofTotal } from "../../../../viz/format";
import { planRows } from "../../../../viz/share-rows";
import { type FaceProps, Foot, Nothing, ShareList, textOf } from "../parts";
import { asOf, feeling } from "../readings";

const supportText = ({ countsOnly, bands }: SegmentResult): string =>
  isEmpty(bands.support) ? "None" : countsOnly ? ofTotal(bands.support) : `${percent(bands.support.share)} · ${bands.support.count}`;

/** How many the medium widget has room for. */
const SHOWN = 4;

export function SegmentsFace(props: FaceProps) {
  const segments = () => props.results.segments;
  const more = () => (segments().length > SHOWN ? `, ${segments().length - SHOWN} more` : "");
  const small = () => segments().some((segment) => segment.countsOnly);
  const items = () =>
    segments().slice(0, SHOWN).map((segment) => ({
      name: segment.name,
      share: segment.countsOnly ? segment.bands.support.count / Math.max(1, segment.bands.support.total) : segment.bands.support.share,
      value: supportText(segment),
    }));
  const silent = () => segments().some(({ bands, sentiment }) => isEmpty(bands.support) || sentiment === null);
  return (
    <If
      when={segments().length > 1 && segments().some(({ bands }) => !isEmpty(bands.support))}
      else={<Nothing>{segments().length > 1 ? nobodyAnswered : "The people are not divided into segments"}</Nothing>}
    >
      <If
        when={props.widget.size === "large"}
        else={
          <View class="flex-1 justify-between">
            <ShareList items={items()} plan={planRows(items().map(textOf), props.room.width, props.room.height - 21)} />
            <Foot>{`${asOf(props.simulation, props.results) ?? "People who support the statement"}${more()}`}</Foot>
          </View>
        }
      >
        <View class="flex-1 justify-between">
          <View class="gap-1.5">
            <View class="flex-row items-end gap-2">
              <View class="flex-1" />
              <Text class={`${captionText} w-[62px] text-right text-muted-foreground`}>Support</Text>
              <Text class={`${captionText} w-[60px] text-right text-muted-foreground`}>Sentiment</Text>
              <Text class={`${captionText} w-[52px] text-right text-muted-foreground`}>{"Change\nin points"}</Text>
            </View>
            <Each of={segments().slice(0, 8)} key={(segment) => segment.id}>
              {(segment) => (
                <View class="flex-row items-center gap-2 border-t border-border pt-1.5">
                  <Cut class="min-w-0 flex-1 text-sm text-foreground">{segment().name}</Cut>
                  <Text class="w-[62px] text-right text-sm tabular-nums text-foreground">{supportText(segment())}</Text>
                  <Text class="w-[60px] text-right text-sm tabular-nums text-foreground">{feeling(segment().sentiment)}</Text>
                  <Text class="w-[52px] text-right text-sm tabular-nums text-foreground">
                    {segment().countsOnly || segment().supportChange === null ? "–" : signedPoints(segment().supportChange!)}
                  </Text>
                </View>
              )}
            </Each>
          </View>
          <Foot>
            {segments().length > 8 ? `and ${segments().length - 8} more` : silent() ? "None: nobody there gave a clear answer" : small() ? "Under 10 people: counts, no change" : "Change since the first answers"}
          </Foot>
        </View>
      </If>
    </If>
  );
}

