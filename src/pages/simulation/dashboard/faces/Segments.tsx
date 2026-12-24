import { Text, View } from "nsh";
import type { SegmentResult } from "../../../../api/types";
import { captionText, Cut, grown, shareAndCount, signedPoints } from "../../../../ui";
import { isEmpty, nobodyAnswered, ofTotal } from "../../../../viz/format";
import { LeftOutLine } from "../../../../viz/LeftOut";
import { SMALL_SEGMENT } from "../../../../viz/limits";
import { isShareNoise, mayBeChance } from "../../../../viz/noise";
import { planRows } from "../../../../viz/share-rows";
import { feeling, ifInDoubt, sinceFirstAnswers } from "../../words/reading";
import { asOf } from "../../words/run";
import { noSegments } from "../../words/segments";
import { captionLine, type FaceProps, Foot, FOOT_GAP, Nothing, ShareList, textOf } from "../parts";

const supportText = ({ countsOnly, bands }: SegmentResult): string =>
  isEmpty(bands.support) ? "None" : countsOnly ? ofTotal(bands.support) : shareAndCount(bands.support);

/** A change that may be chance is no number to compare segments by. The detail has it. */
const isNoise = ({ supportChange, supportChangeBeyondNoise }: SegmentResult): boolean => isShareNoise(supportChange, supportChangeBeyondNoise);
const isShown = (segment: SegmentResult): boolean => !segment.countsOnly && segment.supportChange !== null && !isNoise(segment);
const changeOf = (segment: SegmentResult): string => (isShown(segment) ? signedPoints(segment.supportChange ?? 0) : "–");

/** The columns, whose heads fit in the wider fonts of some systems too. */
const COLUMN = { support: 62, sentiment: 68, change: 60 };

const footHeight = (): number => captionLine() + FOOT_GAP;
/** How many each size has room for. */
const SHOWN = { medium: 4, large: 8 };
/** Up to so many in the large size, each has room for a second line of its name. */
const ROOMY = 5;

export function SegmentsFace(props: FaceProps) {
  const segments = () => props.results.segments;
  const small = () => segments().some((segment) => segment.countsOnly);
  const items = () =>
    segments().slice(0, SHOWN.medium).map((segment) => ({
      name: segment.name,
      share: segment.countsOnly ? segment.bands.support.count / Math.max(1, segment.bands.support.total) : segment.bands.support.share,
      value: supportText(segment),
    }));
  const plan = () =>
    planRows(items().map(textOf), props.room.width, props.room.height - footHeight() - (doubted() ? captionLine() : 0), { restElsewhere: true });
  const more = () => (segments().length > plan().forms.length ? `, ${segments().length - plan().forms.length} more` : "");
  const note = () => {
    if (segments().length > SHOWN.large) return `and ${segments().length - SHOWN.large} more`;
    if (silent()) return "None: no clear answers there";
    if (small()) return `Under ${SMALL_SEGMENT} people: counts only`;
    const noisy = segments().some(isNoise);
    if (changes()) return `Change ${sinceFirstAnswers}${noisy ? `, – if it ${mayBeChance}` : ""}`;
    return noisy ? `Changes ${sinceFirstAnswers} ${mayBeChance}` : "";
  };
  /** Whether any segment has a change to show. Without one there is no column for them. */
  const changes = () => segments().slice(0, SHOWN.large).some(isShown);
  /** Everyone's views, where so many are missing that the segments could differ in another way. */
  const doubted = () => ifInDoubt(props.results.support.responses);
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
            <ShareList items={items()} plan={plan()} restElsewhere />
            <View>
              <LeftOutLine responses={doubted()} form="count" />
              <Foot>{`${asOf(props.simulation, props.results) ?? "People who support the statement"}${more()}`}</Foot>
            </View>
          </View>
        }
      >
        <View class="flex-1 justify-between">
          <View class="gap-1.5">
            <View class="flex-row items-end gap-2">
              <View class="flex-1" />
              <Text class={`${captionText} text-right text-muted-foreground`} style={{ width: grown(COLUMN.support) }}>Support</Text>
              <Text class={`${captionText} text-right text-muted-foreground`} style={{ width: grown(COLUMN.sentiment) }}>Sentiment</Text>
              <If when={changes()}>
                <Text class={`${captionText} text-right text-muted-foreground`} style={{ width: grown(COLUMN.change) }}>{"Change\nin points"}</Text>
              </If>
            </View>
            <Each of={segments().slice(0, SHOWN.large)} key={(segment) => segment.id}>
              {(segment) => (
                <View class="flex-row items-center gap-2 border-t border-border pt-1.5">
                  <Cut class="min-w-0 flex-1 text-sm leading-4 text-foreground" lines={segments().length > ROOMY ? 1 : 2}>{segment().name}</Cut>
                  <Text class="text-right text-sm tabular-nums text-foreground" style={{ width: grown(COLUMN.support) }}>{supportText(segment())}</Text>
                  <Text class="text-right text-sm tabular-nums text-foreground" style={{ width: grown(COLUMN.sentiment) }}>{feeling(segment().sentiment)}</Text>
                  <If when={changes()}>
                    <Text class="text-right text-sm tabular-nums text-foreground" style={{ width: grown(COLUMN.change) }}>
                      {changeOf(segment())}
                    </Text>
                  </If>
                </View>
              )}
            </Each>
          </View>
          <View class="gap-1">
            <LeftOutLine responses={doubted()} form="parts" />
            <Foot>{note()}</Foot>
          </View>
        </View>
      </If>
    </If>
  );
}

