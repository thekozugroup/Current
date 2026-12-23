import { effect, keymap, Text, View } from "nsh";
import { titleBar } from "nsh/desktop";
import { ChevronLeft, ChevronRight, CopyPlus, Ellipsis, Share } from "nsh-icon-lucide";
import type { SimulationSummary, Space } from "../api/types";
import { HomePage } from "../pages/HomePage";
import { NewSimulationPage } from "../pages/NewSimulationPage";
import { SettingsPage } from "../pages/SettingsPage";
import { SimulationPage } from "../pages/SimulationPage";
import { setEditing } from "../pages/simulation/dashboard/layout-store";
import { liveRun } from "../pages/simulation/run-store";
import { SpacePage } from "../pages/SpacePage";
import { simulations } from "../state/library";
import { sidebarVisible } from "../state/preferences";
import { currentSimulation, openSimulation, route, selectedSimulation, selectedSpace, setTab, type SimulationTab } from "../state/router";
import {
  canExport,
  canStop,
  duplicateAndOpen,
  exportSimulation,
  stopSimulation,
} from "../state/simulation-actions";
import { Button, captionText, Icon, IconButton, Menu, type MenuEntry, type Option, RoundTicks, Tabs } from "../ui";
import { askToRun } from "./dialogs";
import { simulationMenu, spaceMenu } from "./entry-menus";
import { TitleBarRow, WindowActions } from "./TitleBarRow";
import { Cut } from "../viz/Cut";
import { endedEarly, phaseParts } from "../viz/format";

const simulationTabs: Option<SimulationTab>[] = [
  { value: "overview", label: "Overview" },
  { value: "simulation", label: "Simulation" },
];

function pageTitle(): string {
  const now = route();
  switch (now.page) {
    case "home":
      return "";
    case "space":
      return selectedSpace()?.name ?? "Space";
    case "simulation":
      return selectedSimulation()?.name ?? "Simulation";
    case "new-simulation":
      return simulations().find((simulation) => simulation.id === now.simulationId)?.name ?? "New simulation";
    case "settings":
      return "Settings";
  }
}

/** The space of the simulation on screen, before its name. */
const parentSpace = (): Space | null => (selectedSimulation() ? selectedSpace() : null);

function pageMenu(): MenuEntry[] {
  const simulation = selectedSimulation();
  if (simulation) {
    const now = route();
    // A dashboard has widgets to arrange as soon as there are numbers for them.
    const arranges = now.page === "simulation" && now.tab === "overview" && simulation.status !== "draft" && (simulation.headline !== null || simulation.status === "running");
    const edit: MenuEntry[] = arranges ? [{ label: "Edit Widgets", onSelect: () => setEditing(true) }, "separator"] : [];
    return [...edit, ...simulationMenu(simulation)];
  }
  const space = selectedSpace();
  return route().page === "space" && space ? spaceMenu(space) : [];
}

/** The simulation whose setup is on screen, when it has a page of its own to go back to. */
function setupOf(): SimulationSummary | null {
  const now = route();
  const simulation = now.page === "new-simulation" ? currentSimulation() : null;
  return simulation && simulation.status !== "draft" ? simulation : null;
}

/** The way from a simulation's setup back to its page, to the tab it was opened from. */
function BackButton(props: { simulation: SimulationSummary; tab: () => SimulationTab }) {
  const back = () => {
    openSimulation(props.simulation.id);
    setTab(props.tab());
  };
  keymap.bind("escape", back, { when: "notEditing" });
  return <IconButton icon={ChevronLeft} label="Back to results" testID="back-to-results" onPress={back} />;
}

const exportMenu = (id: string): MenuEntry[] => [
  { label: "Report as Markdown…", onSelect: () => void exportSimulation(id, "markdown") },
  { label: "Data as JSON…", onSelect: () => void exportSimulation(id, "json") },
];

/** What can be done with the simulation on screen now, by where its run stands. */
function SimulationActions(props: { simulation: SimulationSummary; tab: SimulationTab }) {
  // The page follows the run more closely than the lists do.
  const run = () => {
    const live = liveRun();
    return live?.id === props.simulation.id ? live : props.simulation;
  };
  return (
    <>
      <If when={canStop(run().status)}>
        <If when={props.tab === "simulation"}>
          <View class="min-w-0 shrink flex-row items-center gap-2 pr-1">
            <RoundTicks progress={run().progress} />
            <View testID="toolbar-phase" class="hidden min-w-0 shrink flex-row @[760px]/toolbar:flex">
              <Cut class={`${captionText} min-w-0 shrink text-muted-foreground`}>{phaseParts(run().progress).words}</Cut>
              <If when={phaseParts(run().progress).count !== ""}>
                <Text class={`${captionText} shrink-0 pl-1 tabular-nums text-muted-foreground`}>{phaseParts(run().progress).count}</Text>
              </If>
            </View>
          </View>
        </If>
        <Button label="Stop" onPress={() => void stopSimulation(props.simulation.id)} />
      </If>
      <If when={endedEarly(run().status)}>
        <Button label="Run again…" onPress={() => askToRun(props.simulation)} />
      </If>
      <If when={run().status === "completed"}>
        <IconButton
          icon={CopyPlus}
          label="Duplicate"
          onPress={() => void duplicateAndOpen(props.simulation.id)}
        />
      </If>
      <If when={canExport({ status: run().status, headline: run().headline })}>
        <Menu
          align="end"
          entries={exportMenu(props.simulation.id)}
          trigger={<IconButton icon={Share} label="Export" testID="export-menu" hasPopup />}
        />
      </If>
    </>
  );
}

/**
 * The content pane's part of the title bar: where the person is, the views of a simulation in the middle,
 * and what can be done here at the end. Everything but the controls drags the window.
 */
function Toolbar() {
  /** The view on screen. A simulation that has not run has no views yet, only its setup. */
  const tab = () => {
    const now = route();
    return now.page === "simulation" && selectedSimulation()?.status !== "draft" ? now.tab : null;
  };
  /** The simulation on screen with its view. */
  const viewed = () => {
    const [simulation, now] = [selectedSimulation(), tab()];
    return simulation && now ? { simulation, tab: now } : null;
  };
  /** The tab a simulation was last on, which its setup leads back to. */
  let lastTab: SimulationTab = "overview";
  effect(() => {
    const now = tab();
    if (now !== null) lastTab = now;
  });
  return (
    <TitleBarRow class="@container/toolbar gap-3">
      <View class="min-w-0 flex-1 flex-row items-center">
        <If when={!sidebarVisible.get()}>
          <WindowActions />
        </If>
        <If when={setupOf()}>
          {(simulation) => (
            <View class={sidebarVisible.get() ? "pl-3" : "pl-1"}>
              <BackButton simulation={simulation()} tab={() => lastTab} />
            </View>
          )}
        </If>
        <View class={`min-w-0 shrink flex-row items-center gap-1.5 ${setupOf() !== null ? "pl-1.5" : sidebarVisible.get() ? "pl-6" : "pl-3"}`}>
          <If when={parentSpace()}>
            {(space) => (
              <>
                <Cut class="hidden max-w-[140px] shrink-0 text-sm text-subtle-foreground @[980px]/toolbar:flex">{space().name}</Cut>
                <View class="hidden @[980px]/toolbar:flex">
                  <Icon icon={ChevronRight} size={12} class="text-subtle-foreground" />
                </View>
              </>
            )}
          </If>
          <Cut role="header" class="shrink min-w-0 text-sm font-semibold text-foreground">{pageTitle()}</Cut>
        </View>
      </View>
      <If when={tab()}>
        {(shown) => (
          <View>
            <Tabs label="Views of this simulation" tabs={simulationTabs} value={shown()} onChange={setTab} />
          </View>
        )}
      </If>
      <View
        class="min-w-0 flex-1 flex-row items-center justify-end gap-1"
        style={{ paddingRight: titleBar().right > 0 ? 12 : 16 }}
      >
        <If when={viewed()}>{(view) => <SimulationActions {...view()} />}</If>
        <If when={pageMenu().length > 0}>
          <Menu
            align="end"
            entries={pageMenu()}
            trigger={<IconButton icon={Ellipsis} label={`More for ${pageTitle()}`} testID="page-menu" hasPopup />}
          />
        </If>
      </View>
    </TitleBarRow>
  );
}

/** The page the sidebar's selection names, under its own part of the title bar. */
export function ContentPane() {
  return (
    <View role="region" accessibilityLabel="Page" class="flex-1 bg-background">
      <Toolbar />
      <If when={route().page === "home"}>
        <HomePage />
      </If>
      <If when={route().page === "space"}>
        <SpacePage />
      </If>
      <If when={route().page === "simulation"}>
        <SimulationPage />
      </If>
      <If when={route().page === "new-simulation"}>
        <NewSimulationPage />
      </If>
      <If when={route().page === "settings"}>
        <SettingsPage />
      </If>
    </View>
  );
}
