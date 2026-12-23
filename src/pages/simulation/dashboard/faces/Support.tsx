import { Text, View } from "nsh";
import { captionText } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { bandNames, bandOrder, intervalText, ofTotal, pointName } from "../../../../viz/format";
import { BandMark } from "../../../../viz/marks";
import { BandBar } from "../../../../viz/OpinionChart";
import { type FaceProps, Foot, SplitFace } from "../parts";

/** The three shares of one point, each beside its mark. */
function BandCounts(props: { name: string; full: string; bands: FaceProps["results"]["support"]["latest"] }) {
  return (
    <View
      accessible
      accessibilityLabel={`${props.full}: ${bandOrder.map((band) => `${ofTotal(props.bands[band])} ${bandNames[band].toLowerCase()}`).join(", ")}`}
      class="gap-1.5"
    >
      <View class="flex-row items-center gap-2.5">
        <Cut class={`${captionText} min-w-0 flex-1 text-muted-foreground`}>{props.name}</Cut>
        <Each of={[...bandOrder]} key={(band) => band}>
          {(band) => (
            <View class="flex-row items-center gap-1">
              <BandMark band={band()} size={8} />
              <Text class={`${captionText} tabular-nums text-foreground`}>{String(props.bands[band()].count)}</Text>
            </View>
          )}
        </Each>
      </View>
      <BandBar bands={props.bands} class="h-3" />
    </View>
  );
}

export function SupportFace(props: FaceProps) {
  const support = () => props.results.support;
  const latestName = () => {
    const last = props.results.opinion.at(-1);
    return last ? pointName(last) : "Latest answers";
  };
  return (
    <SplitFace {...props}>
      {() => (
        <View class="gap-3">
          <If when={support().change !== null || props.results.opinion.length > 1}>
            <BandCounts name="First" full="First answers" bands={support().baseline} />
          </If>
          <BandCounts name="Latest" full={latestName()} bands={support().latest} />
          <Foot>{intervalText(support().latest.support)}</Foot>
        </View>
      )}
    </SplitFace>
  );
}

