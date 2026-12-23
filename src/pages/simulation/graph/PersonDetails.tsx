import { effect, Scroll, signal, Text, View } from "nsh";
import { X } from "nsh-icon-lucide";
import { type ApiError, request } from "../../../api/client";
import type { AgentDetail, GraphFrame } from "../../../api/types";
import { createNewest } from "../../../state/answers";
import { captionText, IconButton, counted, people } from "../../../ui";
import { Cut } from "../../../viz/Cut";
import { Part } from "../../../viz/Part";
import { StanceLine } from "../../../viz/StanceLine";
import { PostRow } from "./PostRow";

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

/** One person: who they are, how their view moved, and what they said. */
export function PersonDetails(props: {
  simulationId: string;
  agentId: string;
  frame: GraphFrame;
  /** Changes when the run has moved on. */
  version: string;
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
  return (
    <View class="flex-1" testID="person-details">
      <View class="h-11 flex-row items-center gap-2 pl-4 pr-2">
        <Cut role="header" class="min-w-0 flex-1 text-sm font-semibold text-foreground">{detail()?.agent.name ?? ""}</Cut>
        <IconButton icon={X} label="Close" onPress={() => props.onClose()} />
      </View>
      <If when={error()}>
        {(failure) => <Text class="px-4 text-sm leading-5 text-muted-foreground">{failure().message}</Text>}
      </If>
      <If when={detail()}>
        {(shown) => (
          <Scroll class="flex-1">
            <View class="gap-5 pb-6">
              <View class="gap-2 px-4">
                <Text class={`${captionText} text-muted-foreground`}>{factsOf(shown())}</Text>
                <Text class="select-text text-sm leading-5 text-foreground">{shown().agent.bio}</Text>
                <If when={shown().agent.traits.length > 0}>
                  <Text class={`${captionText} text-muted-foreground`}>
                    {`Traits: ${shown().agent.traits.join(", ")}`}
                  </Text>
                </If>
                <Text class={`${captionText} tabular-nums text-muted-foreground`}>
                  {`Follows ${people(shown().following.length)} · ${counted(shown().followers.length, "follower", "followers")}`}
                </Text>
              </View>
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
