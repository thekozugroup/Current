import { effect, List, signal, Text, View } from "nsh";
import type { Graph, Results } from "../../../api/types";
import { wasAsked } from "../../../state/arrival";
import { counted, type Focusable, grown, type Option, SegmentedControl } from "../../../ui";
import { pointName } from "../../../viz/format";
import type { RunStore } from "../run-store";
import { PeopleList } from "./PeopleList";
import { PersonDetails } from "./PersonDetails";
import { PostRow } from "./PostRow";
import { createPostFeed } from "./posts";
import { ThemeSelect } from "./ThemeSelect";

type Listing = "posts" | "people";
const listings: Option<Listing>[] = [
  { value: "posts", label: "Posts" },
  { value: "people", label: "People" },
];

/** What was said at the point on screen, or about one theme, or who a selected person is. */
export function Inspector(props: {
  run: RunStore;
  graph: Graph;
  results: Results | null;
  version: string;
  /** Gives the focus to the graph, where a person was who no list opened. */
  onLeave: () => void;
}) {
  const listing = signal<Listing>("posts");
  const frame = () => props.graph.frames[props.run.frame()];
  const theme = () => props.run.theme();
  // Nobody posts in the final poll, so its list is everything that was said before it.
  const whole = () => theme() !== null || frame().stage === "final";
  const feed = createPostFeed(() =>
    listing() !== "posts"
      ? null
      : {
          filter: { id: props.run.id, ...(theme() === null ? {} : { themeId: theme() }), ...(whole() ? {} : { round: frame().round }) },
          version: props.version,
        },
  );
  const caption = () => {
    const posts = counted(feed.total(), "post", "posts");
    return whole() ? `${posts}, all rounds` : `${posts}, ${pointName(frame()).toLowerCase()}`;
  };
  const empty = () => feed.error()?.message ?? (feed.ready() ? "Nobody posted at this point." : "");
  const themes = () => props.results?.themes.items ?? [];
  /** Whether the Overview opened the person or the posts of the theme here, which then take the focus. */
  const asked = { person: wasAsked("person", props.run.id), posts: wasAsked("posts", props.run.id) };
  /** Returns the focus from a person who took it: to their row in a list, or to the graph. */
  let back: (() => void) | null = asked.person ? props.onLeave : null;
  effect(() => {
    // Let go of in the graph, which has the focus then.
    if (props.run.person() === null) back = null;
  });
  const focusTheme = (field: Focusable) => {
    if (asked.posts) setTimeout(() => field.focus(), 0);
    asked.posts = false;
  };
  const open = (agentId: string, returns: () => void) => {
    back = returns;
    props.run.selectPerson(agentId);
  };
  const close = () => {
    const returns = back ?? props.onLeave;
    props.run.selectPerson(null);
    // The list is there again after this.
    setTimeout(returns, 0);
  };
  const isOpen = () => props.run.person() !== null;
  return (
    <View class="flex-1">
      {/* Stays there under a person, so that it is where it was left. */}
      <View class={isOpen() ? "hidden" : "flex-1"}>
        <View class="flex-row items-center gap-3 px-4" style={{ height: grown(44) }}>
          <View>
            <SegmentedControl label="List" options={listings} value={listing()} onChange={(next) => listing.set(next)} />
          </View>
          <If when={listing() === "posts" && themes().length > 0}>
            <ThemeSelect themes={themes()} value={theme()} onChange={props.run.selectTheme} ref={focusTheme} />
          </If>
        </View>
        <If when={listing() === "posts"} else={<PeopleList graph={props.graph} frame={frame()} onSelect={open} />}>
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
            {(post) => <PostRow post={post()} dated={whole()} onSelectAuthor={open} />}
          </List>
        </If>
      </View>
      <If when={props.run.person()}>
        {(person) => (
          <PersonDetails
            simulationId={props.run.id}
            agentId={person()}
            graph={props.graph}
            frame={frame()}
            version={props.version}
            takesFocus={back !== null}
            onClose={close}
          />
        )}
      </If>
    </View>
  );
}
