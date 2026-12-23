import { Text, View } from "nsh";
import { titleBar } from "nsh/desktop";
import { Ellipsis } from "nsh-icon-lucide";
import { HomePage } from "../pages/HomePage";
import { NewSimulationPage } from "../pages/NewSimulationPage";
import { SettingsPage } from "../pages/SettingsPage";
import { SimulationPage } from "../pages/SimulationPage";
import { SpacePage } from "../pages/SpacePage";
import { sidebarVisible } from "../state/preferences";
import { route, selectedSimulation, selectedSpace, setTab, type SimulationTab } from "../state/router";
import { IconButton, Menu, Tabs, type MenuEntry, type Option } from "../ui";
import { simulationMenu, spaceMenu } from "./entry-menus";
import { TitleBarRow, WindowActions } from "./TitleBarRow";

const simulationTabs: Option<SimulationTab>[] = [
  { value: "overview", label: "Overview" },
  { value: "simulation", label: "Simulation" },
];

function pageTitle(): string {
  switch (route().page) {
    case "home":
      return "";
    case "space":
      return selectedSpace()?.name ?? "Space";
    case "simulation":
      return selectedSimulation()?.name ?? "Simulation";
    case "new-simulation":
      return "New simulation";
    case "settings":
      return "Settings";
  }
}

function pageMenu(): MenuEntry[] {
  const now = route();
  const simulation = selectedSimulation();
  if (simulation) return simulationMenu(simulation);
  const space = selectedSpace();
  return now.page === "space" && space ? spaceMenu(space) : [];
}

function PageTitle() {
  const tab = () => {
    const now = route();
    return now.page === "simulation" ? now.tab : null;
  };
  return (
    <TitleBarRow class="gap-3">
      <View class="min-w-0 flex-1 flex-row items-center">
        <If when={!sidebarVisible.get()}>
          <WindowActions />
        </If>
        <Text
          role="header"
          class={`min-w-0 text-sm font-semibold text-foreground ${sidebarVisible.get() ? "pl-6" : "pl-3"}`}
          style={{ numberOfLines: 1, flexShrink: 1 }}
        >
          {pageTitle()}
        </Text>
        <If when={pageMenu().length > 0}>
          <View class="pl-1">
            <Menu
              entries={pageMenu()}
              trigger={<IconButton icon={Ellipsis} label={`More for ${pageTitle()}`} testID="page-menu" hasPopup />}
            />
          </View>
        </If>
      </View>
      <If when={tab() !== null}>
        <View style={{ paddingRight: titleBar().right > 0 ? 12 : 16 }}>
          <Tabs label="Views of this simulation" tabs={simulationTabs} value={tab()!} onChange={setTab} />
        </View>
      </If>
    </TitleBarRow>
  );
}

/** The page the sidebar's selection names, under its own part of the title bar. */
export function ContentPane() {
  return (
    <View role="region" accessibilityLabel="Page" class="flex-1 bg-background">
      <PageTitle />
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
