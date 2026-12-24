import { effect, keymap, Text, View, type JSX } from "nsh";
import { titleBar } from "nsh/desktop";
import { ChevronLeft, ChevronRight, CopyPlus, Ellipsis, Share } from "nsh-icon-lucide";
import type { SimulationSummary, Space } from "../api/types";
import { HomePage } from "../pages/HomePage";
import { NewSimulationPage } from "../pages/NewSimulationPage";
import { SettingsPage } from "../pages/SettingsPage";
import { SimulationPage } from "../pages/SimulationPage";
import { hasDashboard, setEditing } from "../pages/simulation/dashboard/layout-store";
import { liveRun } from "../pages/simulation/run-store";
import { SpacePage } from "../pages/SpacePage";
import { canCompare, openComparison } from "../pages/space/comparing";
import { goByFocus, goesWithPage } from "../state/arrival";
import { simulations } from "../state/library";
import { openForm } from "../state/open-form";
import { sidebarVisible } from "../state/preferences";
import { closeSettings, currentSimulation, openSimulation, route, selectedSimulation, selectedSpace, setTab, type SimulationTab } from "../state/router";
import {
  canExport,
  canStop,
  exportNames,
  duplicateAndOpen,
  exportSimulation,
} from "../state/simulation-actions";
import { Button, captionText, Cut, FontWidth, Icon, IconButton, Menu, type MenuEntry, notSavedYet, type Option, RoundTicks, StatusDot, Tabs } from "../ui";
import { askToRun, askToStop } from "./dialogs";
import { simulationMenu, spaceMenu } from "./entry-menus";
import { createHandover, pageStop } from "./page-focus";
import { PageView } from "./PageView";
import { shortcuts } from "../state/shortcuts";
import { TitleBarRow, WindowActions } from "./TitleBarRow";
import { endedEarly, phaseParts } from "../viz/format";

const simulationTabs: (Option<SimulationTab> & { shortcut: string })[] = [
  { value: "overview", label: "Overview", shortcut: shortcuts.overview },
  { value: "simulation", label: "Simulation", shortcut: shortcuts.simulation },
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

/**
 * The view on screen. A simulation that has not run has no views yet, only its setup. Nor are there any while that
 * setup stays for its changes after a run somewhere else: the notice above it leads to the results.
 */
const tab = (): SimulationTab | null => {
  const now = route();
  return now.page === "simulation" && selectedSimulation()?.status !== "draft" && openForm() === null ? now.tab : null;
};

/** A control of the title bar that not every page has. The page takes the focus from it as it goes. */
function BarPart(props: { class?: string; children: JSX.Element }) {
  return (
    <View {...goesWithPage()} class={props.class}>
      {props.children}
    </View>
  );
}

function pageMenu(): MenuEntry[] {
  const simulation = selectedSimulation();
  if (simulation) {
    const now = route();
    const arranges = now.page === "simulation" && now.tab === "overview" && hasDashboard();
    const edit: MenuEntry[] = arranges ? [{ label: "Edit Widgets", onSelect: () => setEditing(true) }, "separator"] : [];
    const compare: MenuEntry[] =
      simulation.status === "completed" && canCompare(simulation)
        ? [{ label: "Compare…", onSelect: () => openComparison(simulation.id) }, "separator"]
        : [];
    return [...edit, ...compare, ...simulationMenu(simulation)];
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

/** The way back from a page that was opened from another one. Escape does the same. */
function BackButton(props: { label: string; testID: string; onPress: () => void }) {
  const byKey = (): void => {
    goByFocus();
    props.onPress();
  };
  keymap.bind("escape", byKey, { when: "notEditing" });
  return <IconButton icon={ChevronLeft} label={props.label} testID={props.testID} onPress={() => props.onPress()} />;
}

const exportMenu = (id: string): MenuEntry[] => [
  { label: exportNames.markdown, onSelect: () => void exportSimulation(id, "markdown") },
  { label: exportNames.json, onSelect: () => void exportSimulation(id, "json") },
];

/** A button that starts or stops the run, and goes away with that. */
function RunButton(props: { label: string; shortcut?: string; onPress: () => void }) {
  const { handlers, used } = createHandover();
  return (
    <View {...handlers}>
      <Button
        label={props.label}
        shortcut={props.shortcut}
        onPress={() => {
          used();
          props.onPress();
        }}
      />
    </View>
  );
}

/** What can be done with the simulation on screen now, by where its run stands. */
function SimulationActions(props: { simulation: SimulationSummary; tab: SimulationTab }) {
  // The page follows the run more closely than the lists do.
  const run = () => {
    const live = liveRun();
    return live?.id === props.simulation.id ? live : props.simulation;
  };
  return (
    <>
      <If when={run().status === "running"}>
        <If when={props.tab === "simulation"}>
          <View class="min-w-0 shrink flex-row items-center gap-2 pr-1">
            <If
              when={run().endUnsaved}
              else={
                <>
                  <RoundTicks progress={run().progress} />
                  <View testID="toolbar-phase" class="hidden min-w-0 shrink flex-row @[760px]/toolbar:flex">
                    <Cut class={`${captionText} min-w-0 shrink text-muted-foreground`}>{phaseParts(run().progress).words}</Cut>
                    <If when={phaseParts(run().progress).count !== ""}>
                      <Text class={`${captionText} shrink-0 pl-1 tabular-nums text-muted-foreground`}>{phaseParts(run().progress).count}</Text>
                    </If>
                  </View>
                </>
              }
            >
              <StatusDot status={run().status} endUnsaved detail={run().error} />
              <View testID="toolbar-phase" class="hidden min-w-0 shrink flex-row @[760px]/toolbar:flex">
                <Cut class={`${captionText} min-w-0 shrink text-muted-foreground`}>{notSavedYet}</Cut>
              </View>
            </If>
          </View>
        </If>
        <If when={canStop(run())}>
          <RunButton label="Stop…" shortcut={shortcuts.stop} onPress={() => askToStop(props.simulation)} />
        </If>
      </If>
      <If when={endedEarly(run().status)}>
        <RunButton label="Run again…" onPress={() => askToRun(props.simulation)} />
      </If>
      <If when={run().status === "completed"}>
        {/* A narrow window has the room for the title. The menu has this too. */}
        <View class="hidden @[760px]/toolbar:flex">
          <IconButton
            icon={CopyPlus}
            label="Duplicate"
            shortcut={shortcuts.duplicate}
            onPress={() => void duplicateAndOpen(props.simulation.id)}
          />
        </View>
      </If>
      <If when={canExport({ status: run().status, headline: run().headline })}>
        <Menu
          align="end"
          entries={exportMenu(props.simulation.id)}
          trigger={<IconButton icon={Share} label="Export" shortcut={shortcuts.export} testID="export-menu" hasPopup />}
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
  /** Where the page on screen leads back to, if anywhere. */
  const back = () => {
    if (route().page === "settings") return { label: "Back", testID: "close-settings", onPress: closeSettings };
    const simulation = setupOf();
    if (!simulation) return null;
    return {
      label: "Back to results",
      testID: "back-to-results",
      onPress: () => {
        openSimulation(simulation.id);
        setTab(lastTab);
      },
    };
  };
  return (
    <TitleBarRow class="@container/toolbar gap-3">
      <View class="min-w-0 flex-1 flex-row items-center">
        <If when={!sidebarVisible.get()}>
          <WindowActions />
        </If>
        <If when={back()}>
          {(way) => (
            <BarPart class={sidebarVisible.get() ? "pl-3" : "pl-1"}>
              <BackButton {...way()} />
            </BarPart>
          )}
        </If>
        <View class={`min-w-0 shrink flex-row items-center gap-1.5 ${back() !== null ? "pl-1.5" : sidebarVisible.get() ? "pl-6" : "pl-3"}`}>
          <If when={parentSpace()}>
            {(space) => (
              <>
                <Each of={[space().name]} key={(name) => name}>
                  {(name) => (
                    <BarPart class="hidden max-w-[140px] shrink-0 @[980px]/toolbar:flex">
                      <Cut stop class="min-w-0 shrink text-sm text-subtle-foreground">{name()}</Cut>
                    </BarPart>
                  )}
                </Each>
                <View class="hidden @[980px]/toolbar:flex">
                  <Icon icon={ChevronRight} size={12} class="text-subtle-foreground" />
                </View>
              </>
            )}
          </If>
          {/* A name is a stop only while it is cut, so another one may be none. */}
          <Each of={[pageTitle()]} key={(title) => title}>
            {(title) => (
              <BarPart class="min-w-0 shrink">
                <Cut stop role="header" class="text-sm font-semibold text-foreground">{title()}</Cut>
              </BarPart>
            )}
          </Each>
        </View>
      </View>
      <If when={tab()}>
        {(shown) => (
          <BarPart>
            <Tabs label="Views of this simulation" tabs={simulationTabs} value={shown()} onChange={setTab} />
          </BarPart>
        )}
      </If>
      {/* The tabs stand in the middle where the title leaves them the room. */}
      <View
        class="shrink-0 flex-row items-center justify-end gap-1 @[760px]/toolbar:min-w-0 @[760px]/toolbar:flex-1"
        style={{ paddingRight: titleBar().right > 0 ? 12 : 16 }}
      >
        <If when={viewed()}>
          {(view) => (
            <BarPart class="min-w-0 shrink flex-row items-center justify-end gap-1">
              <SimulationActions {...view()} />
            </BarPart>
          )}
        </If>
        <If when={pageMenu().length > 0}>
          <BarPart>
            <Menu align="end" entries={pageMenu()} trigger={<PageMenuButton />} />
          </BarPart>
        </If>
      </View>
    </TitleBarRow>
  );
}

function PageMenuButton() {
  return <IconButton ref={pageStop("menu")} icon={Ellipsis} label={`More for ${pageTitle()}`} testID="page-menu" hasPopup />;
}

/** The page the sidebar's selection names, under its own part of the title bar. */
export function ContentPane() {
  return (
    <View role="region" accessibilityLabel="Page" class="flex-1 bg-background">
      <FontWidth />
      <Toolbar />
      <PageView label={route().page === "new-simulation" ? "Setup" : pageTitle()}>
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
      </PageView>
    </View>
  );
}
