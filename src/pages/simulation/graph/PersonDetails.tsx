import { effect, Scroll, signal, Text, View, type ViewRef } from "nsh";
import { X } from "nsh-icon-lucide";
import { type ApiError, request } from "../../../api/client";
import type { AgentDetail, Graph, GraphFrame } from "../../../api/types";
import { createNewest } from "../../../state/answers";
import { captionText, counted, createScrollKeys, Cut, grown, IconButton, Part } from "../../../ui";
import { focusRingInside } from "../../../ui/styles";
import { inList, pointName } from "../../../viz/format";
import { StanceLine } from "../../../viz/StanceLine";
import { PostRow } from "./PostRow";
import { actionRelations, followRelations, type Relation } from "./relations";

/** Reads a person again when the run has moved on. */
function createPerson(query: () => { id: string; agentId: string; version: string }) {
  const detail = signal<AgentDetail | null>(null);
  const error = signal<ApiError | null>(null);
  const newest = createNewest();
  effect(() => {
    const { id, agentId } = query();
    void newest(
      () => request("simulations/agent", { id, agentId }),
      (next) => {
        detail.set(next);
        error.set(null);
      },
      (failure) => error.set(failure),
    );
  });
  return { detail, error };
}

const factsOf = ({ agent, segmentName }: AgentDetail): string =>
  [`${agent.age} years old`, agent.occupation, agent.location, segmentName].filter(Boolean).join(" · ");

/** Names under what they have to do with the person, a line for each kind. */
function Relations(props: { relations: Relation[] }) {
  return (
    <Each of={props.relations} key={({ label }) => label}>
      {(relation) => (
        <Text class={`${captionText} text-muted-foreground`}>{`${relation().label} ${inList(relation().names)}`}</Text>
      )}
    </Each>
  );
}

/** One person: who they are, how their view moved, and what they said. */
export function PersonDetails(props: {
  simulationId: string;
  agentId: string;
  graph: Graph;
  frame: GraphFrame;
  /** Changes when the run has moved on. */
  version: string;
  /** Whether it was opened from a list or the Overview, from which the focus comes here. The graph keeps it while the arrows go on. */
  takesFocus: boolean;
  onClose: () => void;
}) {
  const { detail, error } = createPerson(() => ({
    id: props.simulationId,
    agentId: props.agentId,
    version: props.version,
  }));
  // The stability check asks the first question again. It is no point of the discussion.
  const views = () => detail()?.trajectory.filter((state) => state.stage !== "stability") ?? [];
  const current = () =>
    views().findIndex((state) => state.stage === props.frame.stage && state.round === props.frame.round);
  const actions = () => actionRelations(props.graph, props.frame, props.agentId);
  const name = () => props.graph.agents.find(({ id }) => id === props.agentId)?.name ?? "";
  // The graph and the scrubber use some of the same keys, so these work only while the focus is in here.
  const keys = createScrollKeys("held");
  return (
    <View
      onFocusIn={keys.hold}
      onFocusOut={keys.release}
      ref={(view: ViewRef) => {
        if (props.takesFocus) setTimeout(() => view.focus(), 0);
      }}
      role="group"
      accessibilityLabel={name()}
      focusable
      captureKeys={["escape"]}
      onKeyDown={({ key }) => {
        if (key === "Escape") props.onClose();
      }}
      class={`flex-1 ${focusRingInside}`}
      testID="person-details"
    >
      <View class="flex-row items-center gap-2 pl-4 pr-2" style={{ height: grown(44) }}>
        <Cut stop role="header" class="min-w-0 flex-1 text-sm font-semibold text-foreground">{name()}</Cut>
        <IconButton icon={X} label="Close" onPress={() => props.onClose()} />
      </View>
      <If when={error()}>
        {(failure) => <Text class="px-4 text-sm leading-5 text-muted-foreground">{failure().message}</Text>}
      </If>
      <If when={detail()}>
        {(shown) => (
          <Scroll {...keys.view} class="flex-1">
            <View {...keys.content} class="gap-5 pb-6">
              <View class="gap-2 px-4">
                <Text class={`${captionText} text-muted-foreground`}>{factsOf(shown())}</Text>
                <Text class="select-text text-sm leading-5 text-foreground">{shown().agent.bio}</Text>
                <If when={shown().agent.traits.length > 0}>
                  <Text class={`${captionText} text-muted-foreground`}>
                    {`Traits: ${shown().agent.traits.join(", ")}`}
                  </Text>
                </If>
                <Relations relations={followRelations(shown())} />
              </View>
              <If when={actions().length > 0}>
                <Part in="panel" title={pointName(props.frame)}>
                  <Relations relations={actions()} />
                </Part>
              </If>
              <If when={views().length > 0}>
                <Part in="panel" title="View over time">
                  <StanceLine states={views()} current={current()} />
                </Part>
              </If>
              <If when={shown().openAnswers.length > 0}>
                <Part in="panel" title="Answers in their own words">
                  <Each of={shown().openAnswers} key={(answer) => answer.outcomeId}>
                    {(answer) => (
                      <View class="gap-0.5">
                        <Text class={`${captionText} text-muted-foreground`}>{answer().prompt}</Text>
                        <Text class="select-text text-sm leading-5 text-foreground">{answer().text}</Text>
                      </View>
                    )}
                  </Each>
                </Part>
              </If>
              <View>
                <Part in="panel" title={counted(shown().posts.length, "post", "posts")}>
                  <If when={shown().posts.length === 0}>
                    <Text class="text-sm text-muted-foreground">No posts yet</Text>
                  </If>
                </Part>
                <Each of={shown().posts} key={(post) => post.id}>
                  {(post) => <PostRow post={post()} dated />}
                </Each>
              </View>
            </View>
          </Scroll>
        )}
      </If>
    </View>
  );
}
