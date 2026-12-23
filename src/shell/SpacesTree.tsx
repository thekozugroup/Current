import { computed, effect, signal, Text, untracked, View } from "nsh";
import { Button as BaseButton, Tree, type TreeItem, type TreeRef } from "nsh/base";
import { ChevronRight, Ellipsis, Plus } from "nsh-icon-lucide";
import type { SimulationSummary, Space } from "../api/types";
import { simulations, simulationsIn, spaces } from "../state/library";
import { openSpaces } from "../state/preferences";
import { openNewSimulation, openSimulation, openSpace, route } from "../state/router";
import { ContextMenu, Icon, IconButton, Menu, rowSurface, RoundTicks, StatusDot } from "../ui";
import { simulationMenu, spaceMenu } from "./entry-menus";

function toggleSpace(id: string): void {
  const open = openSpaces.get();
  openSpaces.set(open.includes(id) ? open.filter((other) => other !== id) : [...open, id]);
}

/** A row's actions: in view under the pointer, while the keyboard is on the row and while their menu is open. */
const actions = (menuOpen: boolean): string =>
  `flex-row items-center ${menuOpen ? "" : "hidden group-hover:flex group-focus-visible:flex"}`;

function SpaceRow(props: { space: Space }) {
  const menuOpen = signal(false);
  return (
    <ContextMenu
      entries={spaceMenu(props.space)}
      trigger={
        <View class="h-7 flex-row items-center pl-2 pr-0.5">
          <BaseButton
            accessibilityLabel={`${openSpaces.get().includes(props.space.id) ? "Collapse" : "Expand"} ${props.space.name}`}
            onPress={() => toggleSpace(props.space.id)}
            hitSlop={{ top: 6, bottom: 6, left: 8, right: 4 }}
            class="mr-2 size-4 items-center justify-center"
          >
            <View class="transition-transform duration-[180ms] group-aria-expanded:rotate-90 motion-reduce:transition-none">
              <Icon icon={ChevronRight} size={14} />
            </View>
          </BaseButton>
          <Text class="mr-1.5 min-w-0 flex-1 text-sm text-foreground group-selected:font-medium" style={{ numberOfLines: 1 }}>
            {props.space.name}
          </Text>
          <View class={actions(menuOpen())}>
            <IconButton
              size="row"
              icon={Plus}
              label={`New simulation in ${props.space.name}`}
              onPress={() => openNewSimulation(props.space.id)}
            />
            <Menu
              align="end"
              entries={spaceMenu(props.space)}
              onOpenChange={(open) => menuOpen.set(open)}
              trigger={<IconButton size="row" icon={Ellipsis} label={`More for ${props.space.name}`} hasPopup />}
            />
          </View>
        </View>
      }
    />
  );
}

function SimulationRow(props: { simulation: SimulationSummary }) {
  const menuOpen = signal(false);
  return (
    <ContextMenu
      entries={simulationMenu(props.simulation)}
      trigger={
        <View class="h-7 flex-row items-center pl-8 pr-0.5">
          <View class="mr-[7px]">
            <StatusDot status={props.simulation.status} />
          </View>
          <Text class="mr-1.5 min-w-0 flex-1 text-sm text-foreground group-selected:font-medium" style={{ numberOfLines: 1 }}>
            {props.simulation.name}
          </Text>
          <If when={props.simulation.status === "running"}>
            <View class="pl-0.5 pr-1.5">
              <RoundTicks progress={props.simulation.progress} />
            </View>
          </If>
          <View class={actions(menuOpen())}>
            <Menu
              align="end"
              entries={simulationMenu(props.simulation)}
              onOpenChange={(open) => menuOpen.set(open)}
              trigger={<IconButton size="row" icon={Ellipsis} label={`More for ${props.simulation.name}`} hasPopup />}
            />
          </View>
        </View>
      }
    />
  );
}

/** Every space with its simulations beneath it. Its rows are the app's main navigation. */
export function SpacesTree() {
  let tree: TreeRef | undefined;
  let justShown: string | null = null;

  const items = computed<TreeItem[]>(() =>
    spaces().map((space) => ({
      id: space.id,
      label: space.name,
      expandable: true,
      children: simulationsIn(space.id).map((simulation) => ({ id: simulation.id, label: simulation.name })),
    })),
  );
  const selected = computed<string | null>(() => {
    const now = route();
    if (now.page === "space") return now.spaceId;
    return now.page === "simulation" ? now.simulationId : null;
  });

  // Scroll to the simulation on screen when something else opened it: a search, a new one.
  effect(() => {
    const now = route();
    if (now.page === "simulation") untracked(() => tree?.revealItem(now.simulationId));
  });

  return (
    <Tree
      ref={(r: TreeRef) => (tree = r)}
      items={items()}
      expanded={openSpaces.get()}
      selected={selected()}
      onExpandedChange={({ expanded }) => {
        // A press on a row also toggles it. The press that brings a space on screen only does that: closing
        // it would hide what was asked for.
        const closed = openSpaces.get().find((id) => !expanded.includes(id));
        if (closed === undefined || (closed === selected() && closed !== justShown)) openSpaces.set(expanded);
      }}
      onSelectedChange={({ selected: id }) => {
        justShown = id;
        setTimeout(() => (justShown = null), 0);
        if (spaces().some((space) => space.id === id)) openSpace(id);
        else openSimulation(id);
      }}
      accessibilityLabel="Spaces"
      class="flex-1 self-stretch"
      listClass="px-2 pb-2"
      itemClass={`mb-0.5 h-7 ${rowSurface}`}
      renderItem={(entry) => {
        const space = () => spaces().find((s) => s.id === entry.id);
        const simulation = () => simulations().find((s) => s.id === entry.id);
        return (
          <>
            <If when={!!space()}>
              <SpaceRow space={space()!} />
            </If>
            <If when={!!simulation()}>
              <SimulationRow simulation={simulation()!} />
            </If>
          </>
        );
      }}
    />
  );
}
