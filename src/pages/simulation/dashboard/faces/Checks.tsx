import { Text, View } from "nsh";
import { captionText, Cut } from "../../../../ui";
import { checksOf } from "../../words/checks";
import { captionLine, type FaceProps, figureHead, FigureFace, Foot, FOOT_GAP, SplitFace, textLine } from "../parts";

function CheckLine(props: { name: string; value: string }) {
  return (
    <View class="flex-row items-baseline gap-3">
      <Cut class="min-w-0 flex-1 text-sm text-foreground">{props.name}</Cut>
      <Text class="text-sm font-medium tabular-nums text-foreground">{props.value}</Text>
    </View>
  );
}

/** The space between two checks. */
const GAP = { medium: 10, large: 8 };
/** A check with the space to the next: its name, which in a large widget has the reason under it. */
const row = { medium: (): number => textLine() + GAP.medium, large: (): number => textLine() + captionLine() + GAP.large };
/** The line under the list, with the space over it. */
const foot = (): number => FOOT_GAP + captionLine();

export function ChecksFace(props: FaceProps) {
  const checks = () => checksOf(props.results);
  const running = () => props.simulation.status === "running";
  const figure = () => (
    <FigureFace {...props} />
  );
  const fits = () => Math.max(1, Math.floor((props.room.height - figureHead() - foot()) / row.large()));
  const rest = () => checks().length - fits();
  return (
    <If when={!props.simulation.sample} else={figure()}>
      <If
        when={props.widget.size === "large"}
        else={
          <SplitFace {...props}>
            {({ height }) => (
              <View style={{ gap: GAP.medium }}>
                <Each of={checks().slice(0, Math.max(1, Math.floor((height - foot()) / row.medium())))} key={(check) => check.name}>
                  {(check) => <CheckLine name={check().short ?? check().name} value={check().value} />}
                </Each>
                <If when={running()}>
                  <Foot>The rest when the run finishes</Foot>
                </If>
              </View>
            )}
          </SplitFace>
        }
      >
        <View class="flex-1 justify-between">
          <View style={{ height: figureHead() }}>{figure()}</View>
          <View style={{ gap: GAP.large }}>
            <Each of={checks().slice(0, fits())} key={(check) => check.name}>
              {(check) => (
                <View>
                  <CheckLine name={check().name} value={check().value} />
                  <Cut class={`${captionText} text-muted-foreground`}>{check().why}</Cut>
                </View>
              )}
            </Each>
          </View>
          <If when={running() || rest() > 0}>
            <Foot>{running() ? "The rest when the run finishes" : `and ${rest()} more`}</Foot>
          </If>
        </View>
      </If>
    </If>
  );
}
