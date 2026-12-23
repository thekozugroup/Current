import { Text, View } from "nsh";
import { captionText } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { type FaceProps, FigureFace, Foot, SplitFace } from "../parts";
import { checksOf } from "../readings";

function CheckLine(props: { name: string; value: string }) {
  return (
    <View class="flex-row items-baseline gap-3">
      <Cut class="min-w-0 flex-1 text-sm text-foreground">{props.name}</Cut>
      <Text class="text-sm font-medium tabular-nums text-foreground">{props.value}</Text>
    </View>
  );
}

/** The figure and the words over a large list. */
const HEAD = 100;
const ROW = 39;

export function ChecksFace(props: FaceProps) {
  const checks = () => checksOf(props.results);
  const running = () => props.simulation.status === "running";
  // Each takes its name, its reason and the space to the next.
  const fits = () => Math.max(1, Math.floor((props.room.height - HEAD - 24) / ROW));
  const rest = () => checks().length - fits();
  return (
    <If when={!props.simulation.sample} else={<FigureFace {...props} width={props.room.width} />}>
      <If
        when={props.widget.size === "large"}
        else={
          <SplitFace {...props}>
            {({ height }) => (
              <View class="gap-2.5">
                <Each of={checks().slice(0, Math.max(1, Math.floor((height - 25) / 26)))} key={(check) => check.name}>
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
          <View style={{ height: HEAD }}>
            <FigureFace {...props} width={props.room.width} />
          </View>
          <View class="gap-2">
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
            <Foot>{running() ? "The rest is checked when the run finishes" : `and ${rest()} more`}</Foot>
          </If>
        </View>
      </If>
    </If>
  );
}
