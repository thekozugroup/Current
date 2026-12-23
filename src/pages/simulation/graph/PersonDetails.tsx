import { cleanup, effect, Scroll, signal, Text, View, type JSX } from "nsh";
import { X } from "nsh-icon-lucide";
import { type ApiError, normalizeError, request } from "../../../api/client";
import type { AgentDetail, GraphFrame } from "../../../api/types";
import { IconButton } from "../../../ui";
import { counted, people } from "../../../viz/format";
import { StanceLine } from "../../../viz/StanceLine";
import { PostRow } from "./PostRow";
import { Cut } from "../../../viz/Cut";

function Part(props: { title: string; children: JSX.Element }) {
  return (
    <View class="gap-2 px-4">
      <Text role="header" class="text-xs font-semibold text-muted-foreground">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

/** Reads a person again when the run has moved on. */
function createPerson(query: () => { id: string; agentId: string; version: string }) {
  const detail = signal<AgentDetail | null>(null);
  const error = signal<ApiError | null>(null);
  let current = 0;
  effect(() => {
    const { id, agentId } = query();
    const number = ++current;
    void request("simulations/agent", { id, agentId }).then(
      (next) => {
        if (number !== current) return;
        detail.set(next);
        error.set(null);
      },
      (reason: unknown) => {
        if (number === current) error.set(normalizeError(reason));
      },
    );
  });
  cleanup(() => current++);
  return { detail, error };
}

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
  const facts = () => {
    const { agent, segmentName } = detail()!;
    return [`${agent.age} years`, agent.occupation, agent.location, segmentName].filter(Boolean).join(" · ");
  };
  return (
    <View class="flex-1" testID="person-details">
      <View class="h-11 flex-row items-center gap-2 pl-4 pr-2">
        <Cut role="header" class="min-w-0 flex-1 text-sm font-semibold text-foreground">{detail()?.agent.name ?? ""}</Cut>
        <IconButton icon={X} label="Close" onPress={() => props.onClose()} />
      </View>
      <If when={error() !== null}>
        <Text class="px-4 text-sm leading-5 text-muted-foreground">{error()!.message}</Text>
      </If>
      <If when={detail() !== null}>
        <Scroll class="flex-1">
          <View class="gap-5 pb-6">
            <View class="gap-2 px-4">
              <Text class="text-[12px] leading-4 text-muted-foreground">{facts()}</Text>
              <Text class="select-text text-sm leading-5 text-foreground">{detail()!.agent.bio}</Text>
              <If when={detail()!.agent.traits.length > 0}>
                <Text class="text-[12px] leading-4 text-muted-foreground">
                  {`Traits: ${detail()!.agent.traits.join(", ")}`}
                </Text>
              </If>
              <Text class="text-[12px] leading-4 tabular-nums text-muted-foreground">
                {`Follows ${people(detail()!.following.length)} · ${counted(detail()!.followers.length, "follower", "followers")}`}
              </Text>
            </View>
            <If when={views().length > 0}>
              <Part title="View over time">
                <View class="flex-row gap-2">
                  <View class="flex-1">
                    <StanceLine states={views()} current={current()} />
                  </View>
                  <View accessibilityElementsHidden class="justify-between py-0.5">
                    <Text class="text-xs text-subtle-foreground">Support</Text>
                    <Text class="text-xs text-subtle-foreground">Neutral</Text>
                    <Text class="text-xs text-subtle-foreground">Oppose</Text>
                  </View>
                </View>
              </Part>
            </If>
            <If when={detail()!.openAnswers.length > 0}>
              <Part title="Answers in their own words">
                <Each of={detail()!.openAnswers} key={(answer) => answer.outcomeId}>
                  {(answer) => (
                    <View class="gap-0.5">
                      <Text class="text-[12px] leading-4 text-muted-foreground">{answer().prompt}</Text>
                      <Text class="select-text text-sm leading-5 text-foreground">{answer().text}</Text>
                    </View>
                  )}
                </Each>
              </Part>
            </If>
            <View>
              <Part title={counted(detail()!.posts.length, "post", "posts")}>
                <If when={detail()!.posts.length === 0}>
                  <Text class="text-sm text-muted-foreground">They have not written anything.</Text>
                </If>
              </Part>
              <Each of={detail()!.posts} key={(post) => post.id}>
                {(post) => <PostRow post={post()} dated />}
              </Each>
            </View>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
