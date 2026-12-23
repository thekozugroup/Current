import { View } from "nsh";
import { AgreementScale, agreementLine } from "../../../../viz/AgreementScale";
import { ScoreLine } from "../../../../viz/ScoreLine";
import { type FaceProps, LineEnds, SplitFace } from "../parts";
import { agreementText } from "../readings";

/** The height of the values under the line, with the space over them. */
const ENDS = 38;

/** Agreement over the rounds, or where it lies on its scale while there is only one point. */
export function AgreementFace(props: FaceProps) {
  const points = () => props.results.opinion;
  return (
    <SplitFace {...props}>
      {({ height }) => (
        <If when={points().length > 1} else={<AgreementScale score={props.results.consensus.score!} />}>
          <View class="gap-1.5">
            <ScoreLine height={height - ENDS} {...agreementLine(points())} />
            <LineEnds points={points()} text={({ consensus }) => agreementText(consensus.score)} />
          </View>
        </If>
      )}
    </SplitFace>
  );
}
