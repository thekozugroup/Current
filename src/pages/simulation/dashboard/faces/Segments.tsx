import { Text, View } from "nsh";
import type { SegmentResult } from "../../../../api/types";
import { captionText, signedPoints } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { isEmpty, nobodyAnswered, ofTotal, shareAndCount } from "../../../../viz/format";
import { SMALL_SEGMENT } from "../../../../viz/limits";
import { planRows } from "../../../../viz/share-rows";
import { feeling, inShort } from "../../words/reading";
import { asOf } from "../../words/run";
import { noSegments } from "../../words/segments";
import { CAPTION_LINE, type FaceProps, Foot, Nothing, ShareList, textOf } from "../parts";

const supportText = ({ countsOnly, bands }: SegmentResult): string =>
  isEmpty(bands.support) ? "None" : countsOnly ? ofTotal(bands.support) : shareAndCount(bands.support);

const changeOf = ({ countsOnly, supportChange }: SegmentResult): string =>
  countsOnly || supportChange === null ? "–" : signedPoints(supportChange);

const FOOT = CAPTION_LINE + 6;
/** How many each size has room for. */
const SHOWN = { medium: 4, large: 8 };

export function SegmentsFace(props: FaceProps) {
  const segments = () => props.results.segments;
  const more = () => (segments().length > SHOWN.medium ? `, ${segments().length - SHOWN.medium} more` : "");
  const small = () => segments().some((segment) => segment.countsOnly);
  const items = () =>
    segments().slice(0, SHOWN.medium).map((segment) => ({
      name: segment.name,
      share: segment.countsOnly ? segment.bands.support.count / Math.max(1, segment.bands.support.total) : segment.bands.support.share,
      value: supportText(segment),
    }));
  const note = () => {
    if (segments().length > SHOWN.large) return `and ${segments().length - SHOWN.large} more`;
    if (silent()) return "None: no clear answers there";
    return small() ? `Under ${SMALL_SEGMENT} people: counts only` : `Change since ${inShort}`;
  };
  const silent = () => segments().some(({ bands, sentiment }) => isEmpty(bands.support) || sentiment === null);
  return (
    <If
      when={segments().length > 1 && segments().some(({ bands }) => !isEmpty(bands.support))}
      else={<Nothing>{segments().length > 1 ? nobodyAnswered : noSegments}</Nothing>}
    >
      <If
        when={props.widget.size === "large"}
        else={
          <View class="flex-1 justify-between">
            <ShareList items={items()} plan={planRows(items().map(textOf), props.room.width, props.room.height - FOOT)} />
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
            <Each of={segments().slice(0, SHOWN.large)} key={(segment) => segment.id}>
              {(segment) => (
                <View class="flex-row items-center gap-2 border-t border-border pt-1.5">
                  <Cut class="min-w-0 flex-1 text-sm text-foreground">{segment().name}</Cut>
                  <Text class="w-[62px] text-right text-sm tabular-nums text-foreground">{supportText(segment())}</Text>
                  <Text class="w-[60px] text-right text-sm tabular-nums text-foreground">{feeling(segment().sentiment)}</Text>
                  <Text class="w-[52px] text-right text-sm tabular-nums text-foreground">
                    {changeOf(segment())}
                  </Text>
                </View>
              )}
            </Each>
          </View>
          <Foot>{note()}</Foot>
        </View>
      </If>
    </If>
  );
}

