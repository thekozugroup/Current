import { View } from "nsh";
import { titleBar } from "nsh/desktop";
import { ChevronRight, CopyPlus, Ellipsis, Share } from "nsh-icon-lucide";
import type { SimulationSummary, Space } from "../api/types";
import { HomePage } from "../pages/HomePage";
import { NewSimulationPage } from "../pages/NewSimulationPage";
import { SettingsPage } from "../pages/SettingsPage";
import { SimulationPage } from "../pages/SimulationPage";
import { liveRun } from "../pages/simulation/run-store";
import { SpacePage } from "../pages/SpacePage";
import { simulations } from "../state/library";
import { sidebarVisible } from "../state/preferences";
import { route, selectedSimulation, selectedSpace, setTab, type SimulationTab } from "../state/router";
import {
  canExport,
  canStop,
  duplicateAndOpen,
  exportSimulation,
  stopSimulation,
} from "../state/simulation-actions";
import { Button, Icon, IconButton, Menu, RoundTicks, Tabs, type MenuEntry, type Option } from "../ui";
import { askToRun } from "./dialogs";
import { simulationMenu, spaceMenu } from "./entry-menus";
import { TitleBarRow, WindowActions } from "./TitleBarRow";
import { Cut } from "../viz/Cut";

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
  if (simulation) return simulationMenu(simulation);
  const space = selectedSpace();
  return route().page === "space" && space ? spaceMenu(space) : [];
}

const exportMenu = (id: string): MenuEntry[] => [
  { label: "Report as Markdown…", onSelect: () => void exportSimulation(id, "markdown") },
  { label: "Data as JSON…", onSelect: () => void exportSimulation(id, "json") },
];

/** What can be done with the simulation on screen now, by where its run stands. */
function SimulationActions(props: { simulation: SimulationSummary; tab: SimulationTab }) {
  // The page follows the run more closely than the lists do.
  const run = () => (liveRun()?.id === props.simulation.id ? liveRun()! : props.simulation);
  return (
    <>
      <If when={canStop(run().status)}>
        <If when={props.tab === "simulation"}>
          <View class="min-w-0 shrink flex-row items-center gap-2 pr-1">
            <RoundTicks progress={run().progress} />
            <Cut
              class="hidden min-w-0 shrink text-[12px] leading-[15px] tabular-nums text-muted-foreground @[760px]/toolbar:flex">{run().progress.message}</Cut>
          </View>
        </If>
        <Button label="Stop" onPress={() => void stopSimulation(props.simulation.id)} />
      </If>
      <If when={run().status === "failed" || run().status === "cancelled"}>
        <Button label="Run again" onPress={() => askToRun(props.simulation)} />
      </If>
      <If when={run().status === "completed"}>
        <IconButton
          icon={CopyPlus}
          label="Duplicate to change something"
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
  const tab = () => {
    const now = route();
    return now.page === "simulation" ? now.tab : null;
  };
  return (
    <TitleBarRow class="@container/toolbar gap-3">
      <View class="min-w-0 flex-1 flex-row items-center">
        <If when={!sidebarVisible.get()}>
          <WindowActions />
        </If>
        <View class={`min-w-0 shrink flex-row items-center gap-1.5 ${sidebarVisible.get() ? "pl-6" : "pl-3"}`}>
          <If when={parentSpace() !== null}>
            <Cut
              class="hidden max-w-[140px] shrink-0 text-sm text-subtle-foreground @[980px]/toolbar:flex">{parentSpace()!.name}</Cut>
            <View class="hidden @[980px]/toolbar:flex">
              <Icon icon={ChevronRight} size={12} class="text-subtle-foreground" />
            </View>
          </If>
          <Cut
            role="header"
            class="shrink min-w-0 text-sm font-semibold text-foreground">{pageTitle()}</Cut>
        </View>
      </View>
      <If when={tab() !== null}>
        <View>
          <Tabs label="Views of this simulation" tabs={simulationTabs} value={tab()!} onChange={setTab} />
        </View>
      </If>
      <View
        class="min-w-0 flex-1 flex-row items-center justify-end gap-1"
        style={{ paddingRight: titleBar().right > 0 ? 12 : 16 }}
      >
        <If when={selectedSimulation() !== null && tab() !== null}>
          <SimulationActions simulation={selectedSimulation()!} tab={tab()!} />
        </If>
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
