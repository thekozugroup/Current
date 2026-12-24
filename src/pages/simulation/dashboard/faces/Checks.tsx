import { Text, View } from "nsh";
import { captionSize, captionText, Cut, safeWidth, textSize } from "../../../../ui";
import { type Check, checksOf } from "../../words/checks";
import { captionLine, type FaceProps, figureHead, FigureFace, Foot, FOOT_GAP, linesOf, SplitFace, textLine } from "../parts";

type Size = "medium" | "large";
/** The space between two checks, and how many lines a name takes at most. A question is told from the others by more than its start. */
const GAP: Record<Size, number> = { medium: 10, large: 8 };
const MOST_LINES = 2;
const VALUE_GAP = 12;

interface Line extends Check {
  /** How many lines the name takes. */
  lines: number;
  /** Whether the value of a name too long to stand beside it has a line of its own, so that the name has all of the width. */
  under: boolean;
}
/** All of an explanation where one line holds it, or its first sentence, which says enough by itself. The detail has all of it. */
const whyIn = (width: number, why: string): string =>
  safeWidth(why, captionSize()) <= width || !why.includes(". ") ? why : why.slice(0, why.indexOf(". ") + 1);
const heightOf = ({ lines, under }: Line): number => (lines + (under ? 1 : 0)) * textLine();

/** The checks that fit in `height`, one of them at least, each with the lines of its name. */
function linesFor(checks: readonly Check[], size: Size, width: number, height: number): Line[] {
  const all = checks.map((check): Line => {
    const name = size === "medium" ? (check.short ?? check.name) : check.name;
    const room = width - VALUE_GAP - safeWidth(check.value, textSize());
    const lines = linesOf(name, room);
    const under = size === "medium" && lines > MOST_LINES;
    return { ...check, name, under, lines: Math.min(MOST_LINES, under ? linesOf(name, width) : lines) };
  });
  let left = height + GAP[size];
  const end = all.findIndex((line) => {
    left -= heightOf(line) + (size === "large" ? captionLine() : 0) + GAP[size];
    return left < 0;
  });
  return end < 0 ? all : all.slice(0, Math.max(1, end));
}

function CheckLine(props: { check: Line }) {
  return (
    <View class={props.check.under ? "" : "flex-row items-baseline"} style={{ gap: props.check.under ? 0 : VALUE_GAP }}>
      <Cut class={`min-w-0 text-sm leading-4 text-foreground ${props.check.under ? "" : "flex-1"}`} lines={props.check.lines}>{props.check.name}</Cut>
      <Text class="text-right text-sm font-medium leading-4 tabular-nums text-foreground">{props.check.value}</Text>
    </View>
  );
}

const othersToCome = "Others when the run finishes";
const andMore = (count: number): string => `and ${count} more`;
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
  /** The checks of the medium size that fit over the line that says how many are left, or that more follow. */
  const besideIn = ({ width, height }: FaceProps["room"]) => {
    const all = linesFor(beside(), "medium", width, height);
    return all.length === beside().length && !running() ? all : linesFor(beside(), "medium", width, height - foot());
  };
  const shown = () => linesFor(checks(), "large", props.room.width, props.room.height - figureHead() - foot() - FOOT_GAP);
  const rest = () => checks().length - shown().length;
  return (
    <If when={!props.simulation.sample} else={figure()}>
      <If
        when={props.widget.size === "large"}
        else={
          <SplitFace {...props}>
            {(room) => {
              const left = () => beside().length - besideIn(room).length;
              return (
                <View style={{ gap: GAP.medium }}>
                  <Each of={besideIn(room)} key={(check) => check.name}>
                    {(check) => <CheckLine check={check()} />}
                  </Each>
                  <If when={left() > 0 || running()}>
                    <Foot>{left() > 0 ? andMore(left()) : "More to come"}</Foot>
                  </If>
                </View>
              );
            }}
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
                  <Cut class={`${captionText} text-muted-foreground`}>{whyIn(props.room.width, check().why)}</Cut>
                </View>
              )}
            </Each>
          </View>
          <If when={running() || rest() > 0}>
            <Foot>{[rest() > 0 ? andMore(rest()) : "", running() ? othersToCome : ""].filter(Boolean).join(" · ")}</Foot>
          </If>
        </View>
      </If>
    </If>
  );
}
