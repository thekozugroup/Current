import { View } from "nsh";
import { setTab } from "../../../state/router";
import { PageScroll } from "../../../ui";
import { endedEarly } from "../../../viz/format";
import { Dashboard } from "../dashboard/Dashboard";
import { EditBar } from "../dashboard/EditBar";
import type { RunStore } from "../run-store";
import { Header, HeaderSkeleton } from "./Header";
import { Doubts, Ended, Running } from "./RunState";

/** What came of a simulation: its question, how its run stands, and a dashboard of its numbers. */
export function Overview(props: { run: RunStore }) {
  const simulation = () => props.run.simulation();
  const results = () => props.run.results();
  const running = () => simulation()?.status === "running";

  /** Edit mode is only there with a dashboard, which says how. */
  let showGallery = (): void => {};

  const showPosts = (themeId: string) => {
    props.run.selectPerson(null);
    props.run.selectTheme(themeId);
    setTab("simulation");
  };
  const showPerson = (agentId: string) => {
    props.run.selectPerson(agentId);
    setTab("simulation");
  };
  return (
    <View class="min-h-0 flex-1">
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
                {/* A run that ended without a single answer has nothing for a dashboard. */}
                <If when={results() !== null || running()}>
                  <Dashboard
                    simulation={shown()}
                    results={results()}
                    run={props.run}
                    onShowPosts={showPosts}
                    onShowPerson={showPerson}
                    onGallery={(show) => (showGallery = show)}
                  />
                </If>
              </>
            )}
          </If>
        </View>
      </PageScroll>
    </View>
  );
}
