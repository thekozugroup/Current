import { Text, View } from "nsh";
import { captionText, Cut, grown, safeWidth } from "../../../../ui";
import { type Check, checksOf } from "../../words/checks";
import { captionLine, type FaceProps, figureHead, FigureFace, Foot, FOOT_GAP, linesOf, SplitFace, textLine } from "../parts";

type Size = "medium" | "large";
/** The space between two checks, and how many lines a name takes at most. A question is told from the others by more than its start. */
const GAP: Record<Size, number> = { medium: 10, large: 8 };
const MOST_LINES: Record<Size, number> = { medium: 3, large: 2 };
const VALUE_GAP = 12;

interface Line extends Check {
  lines: number;
}

/** The checks that fit in `height`, one of them at least, each with the lines of its name. */
function linesFor(checks: readonly Check[], size: Size, width: number, height: number): Line[] {
  const all = checks.map((check): Line => {
    const name = size === "medium" ? (check.short ?? check.name) : check.name;
    const room = width - VALUE_GAP - safeWidth(check.value, grown(13));
    const lines = safeWidth(name, grown(13)) <= room ? 1 : Math.max(2, linesOf(name, room));
    return { ...check, name, lines: Math.min(MOST_LINES[size], lines) };
  });
  let left = height + GAP[size];
  const end = all.findIndex(({ lines }) => {
    left -= lines * textLine() + (size === "large" ? captionLine() : 0) + GAP[size];
    return left < 0;
  });
  return end < 0 ? all : all.slice(0, Math.max(1, end));
}

function CheckLine(props: { check: Line }) {
  return (
    <View class="flex-row items-baseline" style={{ gap: VALUE_GAP }}>
      <Cut class="min-w-0 flex-1 text-sm leading-4 text-foreground" lines={props.check.lines}>{props.check.name}</Cut>
      <Text class="text-sm font-medium leading-4 tabular-nums text-foreground">{props.check.value}</Text>
    </View>
  );
}

/** The line under the list, with the space over it. */
const foot = (): number => FOOT_GAP + captionLine();

export function ChecksFace(props: FaceProps) {
  const checks = () => checksOf(props.results);
  /** Beside the figure there is room for few, so what holds for everyone makes way for the questions that somebody is missing from. */
  const beside = () => {
    const { answered, planned } = props.results.reliability;
    return answered === planned ? checks().slice(1) : checks();
  };
  const running = () => props.simulation.status === "running";
  const figure = () => (
    <FigureFace {...props} />
  );
  const shown = () => linesFor(checks(), "large", props.room.width, props.room.height - figureHead() - foot() - FOOT_GAP);
  const rest = () => checks().length - shown().length;
  return (
    <If when={!props.simulation.sample} else={figure()}>
      <If
        when={props.widget.size === "large"}
        else={
          <SplitFace {...props}>
            {({ width, height }) => (
              <View style={{ gap: GAP.medium }}>
                <Each of={linesFor(beside(), "medium", width, height - (running() ? foot() : 0))} key={(check) => check.name}>
                  {(check) => <CheckLine check={check()} />}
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
            <Each of={shown()} key={(check) => check.name}>
              {(check) => (
                <View>
                  <CheckLine check={check()} />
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
