import { View } from "nsh";
import { AgreementScale, agreementLine } from "../../../../viz/AgreementScale";
import { known } from "../../../../viz/format";
import { LINE_ENDS_HEIGHT, LineEnds } from "../../../../viz/LineEnds";
import { ScoreLine } from "../../../../viz/ScoreLine";
import { agreementText } from "../../words/reading";
import { type FaceProps, SplitFace } from "../parts";

/** The values under the line, with the space over them. */
const ENDS = LINE_ENDS_HEIGHT + 8;

/** Agreement over the rounds, or where it lies on its scale while there is only one point. */
export function AgreementFace(props: FaceProps) {
  const points = () => props.results.opinion;
  return (
    <SplitFace {...props}>
      {({ height }) => (
        <If when={points().length > 1} else={<If when={known(props.results.consensus.score)}>{(score) => <AgreementScale score={score().value} />}</If>}>
          <View class="gap-1.5">
            <ScoreLine height={height - ENDS} {...agreementLine(points())} />
            <LineEnds points={points()} text={({ consensus }) => agreementText(consensus.score)} />
          </View>
        </If>
      )}
    </SplitFace>
  );
}
