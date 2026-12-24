import { Text, View } from "nsh";
import type { MindsChanged } from "../../../../api/types";
import { captionText, Cut, percent, signed } from "../../../../ui";
import { flowTableHeight, FlowTable } from "../../../../viz/FlowTable";
import { intervalText } from "../../../../viz/format";
import { StanceMark } from "../../../../viz/marks";
import { furthest, movesOf } from "../../words/moves";
import { reasonFor } from "../../words/run";
import { captionLine, type FaceProps, figureLine, figureText, Foot, Nothing, SplitFace, textLine } from "../parts";

function MoveList(props: { moves: { name: string; count: number }[]; limit: number }) {
  return (
    <View class="gap-2">
      <Each of={props.moves.slice(0, props.limit)} key={(move) => move.name}>
        {(move) => (
          <View class="flex-row items-baseline gap-2">
            <Cut class="min-w-0 flex-1 text-sm text-foreground">{move().name}</Cut>
            <Text class="text-sm font-medium tabular-nums text-foreground">{String(move().count)}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

const ROW_GAP = 6;
const furthestRow = (): number => ROW_GAP + textLine();
/** The least space between the parts of a large widget, and the space that its rows leave them where they can. */
const PART_GAP = 12;
const PART_SPACE = 36;
/** What stands over the people who moved furthest in a large widget. */
const overFurthest = (): number => figureLine() + PART_SPACE + flowTableHeight() + PART_SPACE + captionLine();

/** Whose view changed by how much, under the figure of a large widget. */
function LargeFace(props: FaceProps & { minds: MindsChanged }) {
  const people = () => furthest(props.run.graph()).slice(0, Math.max(1, Math.floor((props.room.height - overFurthest()) / furthestRow())));
  const changed = () => props.minds.changed;
  return (
    <View class="flex-1 justify-between" style={{ gap: PART_GAP }}>
      <Text class={figureText}>
        {String(changed().count)}
        <Text class="text-sm font-normal text-muted-foreground">{` of ${changed().total} · ${percent(changed().share)}`}</Text>
      </Text>
      <FlowTable minds={props.minds} />
      <View style={{ gap: ROW_GAP }}>
        <Foot>Moved furthest</Foot>
        <Each of={people()} key={(one) => one.id}>
          {(one) => (
            <View class="flex-row items-center gap-1.5">
              <Cut class="min-w-0 flex-1 text-sm text-foreground">{one().name}</Cut>
              <StanceMark stance={one().from} />
              <Text class={`${captionText} tabular-nums text-muted-foreground`}>{`${signed(one().from)} to ${signed(one().to)}`}</Text>
              <StanceMark stance={one().to} />
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

function MediumFace(props: FaceProps & { minds: MindsChanged }) {
  const moves = () => movesOf(props.minds);
  return (
    <SplitFace {...props}>
      {() => (
        <If when={moves().length > 0} else={<Foot>Nobody ended in another view</Foot>}>
          <View class="gap-2.5">
            <MoveList moves={moves()} limit={3} />
            <Foot>{intervalText(props.minds.changed)}</Foot>
          </View>
        </If>
      )}
    </SplitFace>
  );
}

export function ChangedFace(props: FaceProps) {
  const Sized = props.widget.size === "medium" ? MediumFace : LargeFace;
  if (props.widget.size === "large") props.run.needGraph();
  return (
    <If when={props.results.mindsChanged} else={<Nothing>{reasonFor("changed", props.simulation, props.results)}</Nothing>}>
      {(minds) => <Sized {...props} minds={minds()} />}
    </If>
  );
}
