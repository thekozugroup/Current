import { effect, signal, Text, untracked, View } from "nsh";
import type { SimulationStatus } from "../../../api/types";
import { askFor } from "../../../state/arrival";
import { setTab } from "../../../state/router";
import { PageScroll } from "../../../ui";
import { endedEarly } from "../../../viz/format";
import { CautionMarks } from "../../../viz/LeftOut";
import { Dashboard } from "../dashboard/Dashboard";
import { EditBar } from "../dashboard/EditBar";
import type { RunStore } from "../run-store";
import { Header, HeaderSkeleton } from "./Header";
import { unusableBecause } from "../words/checks";
import { stoppedText } from "../words/run";
import { Doubts, Ended, Running } from "./RunState";

/** What came of a simulation: its question, how its run stands, and a dashboard of its numbers. */
export function Overview(props: { run: RunStore }) {
  const simulation = () => props.run.simulation();
  const results = () => props.run.results();
  const running = () => simulation()?.status === "running";

  /** Said once when a run ends while its page is open, for those who do not see its line go. */
  const news = signal("");
  let before: SimulationStatus | undefined;
  effect(() => {
    const status = simulation()?.status;
    if (before === "running" && status !== undefined && status !== "running") {
      const over = untracked(simulation)!;
      const words = status === "completed" ? "The run is finished" : status === "failed" ? `This run failed. ${over.error ?? ""}` : stoppedText(over, untracked(results));
      queueMicrotask(() => news.set(words));
    }
    before = status;
  });

  /** Edit mode is only there with a dashboard, which says how. */
  let showGallery = (): void => {};

  const showPosts = (themeId: string) => {
    props.run.selectPerson(null);
    props.run.selectTheme(themeId);
    askFor("posts", props.run.id);
    setTab("simulation");
  };
  const showPerson = (agentId: string) => {
    props.run.selectPerson(agentId);
    askFor("person", props.run.id);
    setTab("simulation");
  };
  return (
    <View class="min-h-0 flex-1">
      <Text role="status" accessibilityLiveRegion="polite" testID="run-news" class="absolute size-px overflow-hidden opacity-0">{news()}</Text>
      <EditBar onShowGallery={() => showGallery()} />
      <PageScroll testID="overview">
        <View class="@container w-full gap-4 px-6 pb-6 pt-5">
          <If when={simulation()} else={<HeaderSkeleton />}>
            {(shown) => (
              <>
                <Header simulation={shown()} />
                <If when={running()}>
                  <Running simulation={shown()} plannedCalls={props.run.plannedCalls()} partial={results() !== null} />
                </If>
                <If when={endedEarly(shown().status)}>
                  <Ended simulation={shown()} results={results()} />
                </If>
                <Doubts results={results()} />
                {/* A dashboard comes with the first answers. */}
                <If when={results()}>
                  {(numbers) => (
                    // Where the page says not to use the result, that one mark is enough.
                    <CautionMarks.Provider value={unusableBecause(numbers()).length > 0 ? "plain" : "marked"}>
                      <Dashboard
                        simulation={shown()}
                        results={numbers()}
                        run={props.run}
                        onShowPosts={showPosts}
                        onShowPerson={showPerson}
                        onGallery={(show) => (showGallery = show)}
                      />
                    </CautionMarks.Provider>
                  )}
                </If>
              </>
            )}
          </If>
        </View>
      </PageScroll>
    </View>
  );
}
