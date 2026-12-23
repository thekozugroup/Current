import { Text, View } from "nsh";
import { captionText, percent, signed } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { intervalText } from "../../../../viz/format";
import { StanceMark } from "../../../../viz/marks";
import { FlowTable } from "../../overview/Flows";
import { furthest } from "../furthest";
import { type FaceProps, figureText, Foot, Nothing, SplitFace } from "../parts";
import { movesOf, reasonFor } from "../readings";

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

export function ChangedFace(props: FaceProps) {
  const minds = () => props.results.mindsChanged!;
  const moves = () => movesOf(minds());
  if (props.widget.size === "medium") {
    return (
      <SplitFace {...props}>
        {() => (
          <If when={moves().length > 0} else={<Foot>Nobody ended in another view</Foot>}>
            <View class="gap-2.5">
              <MoveList moves={moves()} limit={3} />
              <Foot>{intervalText(minds().changed)}</Foot>
            </View>
          </If>
        )}
      </SplitFace>
    );
  }
  props.run.needGraph();
  return (
    <If when={props.results.mindsChanged !== null} else={<Nothing>{reasonFor("changed", props.simulation, props.results)}</Nothing>}>
      <View class="flex-1 justify-between gap-3">
        <Text class={figureText}>
          {String(minds().changed.count)}
          <Text class="text-sm font-normal text-muted-foreground">{` of ${minds().changed.total} · ${percent(minds().changed.share)}`}</Text>
        </Text>
        <FlowTable minds={minds()} />
        <View class="gap-1.5">
          <Foot>Moved furthest</Foot>
          <Each of={furthest(props.run.graph()).slice(0, Math.max(1, Math.floor((props.room.height - 218) / 22)))} key={(one) => one.name}>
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
    </If>
  );
}

