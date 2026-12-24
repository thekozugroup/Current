import { computed, List, signal, Text, View, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { Agent, Graph, GraphFrame } from "../../../api/types";
import { createCuts, Cut, Input, people, rowSurface, Spoken } from "../../../ui";
import { positionNames, positionOf } from "../../../viz/format";
import { BandMark } from "../../../viz/marks";

/** The people whose name, occupation or segment has every word of `text`. */
export function findPeople({ agents, segments }: Pick<Graph, "agents" | "segments">, text: string): Agent[] {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return agents;
  const segmentNames = new Map(segments.map(({ id, name }) => [id, name]));
  return agents.filter(({ name, occupation, segmentId }) => {
    const about = `${name} ${occupation} ${segmentNames.get(segmentId ?? "") ?? ""}`.toLowerCase();
    return words.every((word) => about.includes(word));
  });
}

/** The people of the graph as a list, for the keyboard, screen readers and whoever looks for someone. */
export function PeopleList(props: { graph: Graph; frame: GraphFrame; onSelect: (agentId: string, back: () => void) => void }) {
  const wanted = signal("");
  const found = computed(() => findPeople(props.graph, wanted()));
  const stances = computed(() => new Map(props.frame.states.map((state) => [state.agentId, state.stance])));
  const viewOf = (agentId: string) => {
    const stance = stances().get(agentId);
    return stance === undefined ? null : positionOf(stance);
  };
  const spoken = ({ id, name, occupation }: Agent) => {
    const view = viewOf(id);
    return `${name}, ${occupation}, ${view === null ? "no view yet" : positionNames[view].toLowerCase()}`;
  };
  /** How many the search found, for those who do not see the list change. */
  const news = () => (wanted().trim() === "" ? "" : found().length === 0 ? "Nobody found" : `${people(found().length)} found`);
  return (
    <View class="flex-1">
      <Spoken text={news()} />
      <View class="px-4 pb-2">
        <Input label="Find a person" hideLabel placeholder="Find a person" testID="find-person" literal value={wanted()} onChange={(text) => wanted.set(text)} />
      </View>
      <List
        each={found()}
        estimatedItemSize={44}
        style={{ flex: 1 }}
        empty={<Text class="px-4 text-sm leading-5 text-muted-foreground">Nobody found. Try a name, an occupation or a segment.</Text>}
      >
        {(agent) => {
          let row: ViewRef | undefined;
          const cuts = createCuts();
          return (
            <View class="px-2 pb-0.5">
              <BaseButton
                ref={(view: ViewRef) => (row = view)}
                tooltip={cuts.tooltip()}
                onFocusIn={cuts.onFocusIn}
                onFocusOut={cuts.onFocusOut}
                accessibilityLabel={spoken(agent())}
                onPress={() => props.onSelect(agent().id, () => row?.focus())}
                class={`flex-row items-center gap-2 px-2 py-1.5 ${rowSurface}`}
              >
                <View class="w-[9px]">
                  <If when={viewOf(agent().id)}>{(view) => <BandMark band={view()} />}</If>
                </View>
                <cuts.Provider value={cuts.report}>
                  <View class="min-w-0 flex-1">
                    <Cut class="text-sm text-foreground">{agent().name}</Cut>
                    <Cut class="text-xs text-subtle-foreground">{agent().occupation}</Cut>
                  </View>
                </cuts.Provider>
              </BaseButton>
            </View>
          );
        }}
      </List>
    </View>
  );
}
