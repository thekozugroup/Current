import { computed, List, signal, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { Graph, GraphFrame, Results } from "../../../api/types";
import { rowSurface, SegmentedControl, type Option, counted } from "../../../ui";
import { pointName, positionNames, positionOf } from "../../../viz/format";
import { BandMark } from "../../../viz/marks";
import type { RunStore } from "../run-store";
import { PersonDetails } from "./PersonDetails";
import { PostRow } from "./PostRow";
import { createPostFeed } from "./posts";
import { ThemeSelect } from "./ThemeSelect";
import { Cut } from "../../../viz/Cut";

type Listing = "posts" | "people";
const listings: Option<Listing>[] = [
  { value: "posts", label: "Posts" },
  { value: "people", label: "People" },
];

/** The people of the graph as a list, for the keyboard and screen readers. */
function PeopleList(props: { graph: Graph; frame: GraphFrame; onSelect: (agentId: string) => void }) {
  const stances = computed(() => new Map(props.frame.states.map((state) => [state.agentId, state.stance])));
  const viewOf = (agentId: string) => {
    const stance = stances().get(agentId);
    return stance === undefined ? null : positionOf(stance);
  };
  return (
    <List each={props.graph.agents} estimatedItemSize={44} style={{ flex: 1 }}>
      {(agent) => (
        <View class="px-2 pb-0.5">
          <BaseButton
            accessibilityLabel={`${agent().name}, ${agent().occupation}, ${viewOf(agent().id) === null ? "no view yet" : positionNames[viewOf(agent().id)!].toLowerCase()}`}
            onPress={() => props.onSelect(agent().id)}
            class={`flex-row items-center gap-2 px-2 py-1.5 ${rowSurface}`}
          >
            <View class="w-[9px]">
              <If when={viewOf(agent().id) !== null}>
                <BandMark band={viewOf(agent().id)!} />
              </If>
            </View>
            <View class="min-w-0 flex-1">
              <Cut class="text-sm text-foreground">{agent().name}</Cut>
              <Cut class="text-xs text-subtle-foreground">{agent().occupation}</Cut>
            </View>
          </BaseButton>
        </View>
      )}
    </List>
  );
}

/** What was said at the point on screen, or about one theme, or who a selected person is. */
export function Inspector(props: { run: RunStore; graph: Graph; results: Results | null; version: string }) {
  const listing = signal<Listing>("posts");
  const frame = () => props.graph.frames[props.run.frame()];
  const theme = () => props.run.theme();
  // Nobody posts in the final poll, so its list is everything that was said before it.
  const whole = () => theme() !== null || frame().stage === "final";
  const feed = createPostFeed(() =>
    listing() !== "posts" || props.run.person() !== null
      ? null
      : {
          filter: { id: props.run.id, ...(theme() === null ? {} : { themeId: theme() }), ...(whole() ? {} : { round: frame().round }) },
          version: props.version,
        },
  );
  const caption = () => {
    const posts = counted(feed.total(), "post", "posts");
    if (theme() !== null) return `${posts}, all rounds`;
    return frame().stage === "final" ? `${posts}, all rounds. The final poll is private.` : `${posts}, ${pointName(frame()).toLowerCase()}`;
  };
  const empty = () => {
    if (feed.error()) return feed.error()!.message;
    return feed.ready() ? "Nobody posted at this point." : "";
  };
  return (
    <If
      when={props.run.person() === null}
      else={
        <PersonDetails
          simulationId={props.run.id}
          agentId={props.run.person()!}
          frame={frame()}
          version={props.version}
          onClose={() => props.run.selectPerson(null)}
        />
      }
    >
      <View class="flex-1">
        <View class="h-11 flex-row items-center gap-3 px-4">
          <View>
            <SegmentedControl label="List" options={listings} value={listing()} onChange={(next) => listing.set(next)} />
          </View>
          <If when={listing() === "posts" && (props.results?.themes.items.length ?? 0) > 0}>
            <ThemeSelect
              themes={props.results!.themes.items}
              value={theme()}
              onChange={props.run.selectTheme}
            />
          </If>
        </View>
        <If
          when={listing() === "posts"}
          else={<PeopleList graph={props.graph} frame={frame()} onSelect={props.run.selectPerson} />}
        >
          <Text testID="posts-caption" class="px-4 pb-2 text-xs tabular-nums text-subtle-foreground">
            {feed.ready() ? caption() : " "}
          </Text>
          <List
            each={feed.posts()}
            estimatedItemSize={110}
            style={{ flex: 1 }}
            onLoadMore={feed.more}
            empty={<Text class="px-4 text-sm leading-5 text-muted-foreground">{empty()}</Text>}
          >
            {(post) => <PostRow post={post()} dated={whole()} onSelectAuthor={props.run.selectPerson} />}
          </List>
        </If>
      </View>
    </If>
  );
}
