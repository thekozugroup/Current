import { cleanup, computed, effect, keymap, signal, Text, untracked, View } from "nsh";
import { Button as BaseButton, Input, Tree, type TreeItem, type TreeRef } from "nsh/base";
import { ChevronRight, Ellipsis, Plus } from "nsh-icon-lucide";
import { LIMITS } from "../api/limits";
import { isGoing } from "../api/status";
import type { SimulationSummary, Space } from "../api/types";
import { goByFocus } from "../state/arrival";
import { renameSimulation, renameSpace, spaces } from "../state/library";
import { unseenNote } from "../state/finished-runs";
import { openSpaces } from "../state/preferences";
import { currentSimulation, openNewSimulation, openSimulation, openSpace, route } from "../state/router";
import { ContextMenu, controlHeight, createResting, Cut, grown, Icon, IconButton, markSize, Menu, RoundTicks, rowSurface, StatusDot, textSize, Tooltip, turning, Unseen } from "../ui";
import { simulationMenu, spaceMenu } from "./entry-menus";
import { formsFor, type NameParts } from "./names";
import { renamingId, startRenaming, stopRenaming } from "./renaming";
import { createTreeRows } from "./tree-rows";

function toggleSpace(id: string): void {
  const open = openSpaces.get();
  openSpaces.set(open.includes(id) ? open.filter((other) => other !== id) : [...open, id]);
}

/** A row's actions: in view under the pointer, while the keyboard is on the row and while their menu is open. */
const actions = (menuOpen: boolean): string =>
  `flex-row items-center ${menuOpen ? "" : "hidden group-hover:flex group-focus-visible:flex"}`;

/** The field that changes a name: Return and leaving the field keep the new name, Escape the old one. */
function RenameField(props: { name: string; maxLength: number; onFinish: (name: string | null) => void }) {
  const before = untracked(() => props.name);
  const text = signal(before);
  const finish = (keep: boolean): void => {
    const next = text().trim();
    props.onFinish(keep && next && next !== before ? next : null);
  };
  keymap.bind("escape", () => finish(false), { when: "always" });
  return (
    <Input
      testID="rename-field"
      accessibilityLabel={`New name for ${before}`}
      value={text()}
      onChange={({ value }) => text.set(value)}
      onSubmit={() => finish(true)}
      onBlur={() => finish(true)}
      autoFocus
      selectTextOnFocus
      maxLength={props.maxLength}
      class="-ml-1.5 mr-1 min-w-0 flex-1 rounded-(--radius-tick) border border-ring bg-background px-[5px] text-sm text-foreground"
      style={{ height: grown(24) }}
    />
  );
}

const rows = createTreeRows();

const nameText = "text-sm text-foreground group-selected:font-medium";

/**
 * A name of which the start is cut and the end stays, "Close the str… at weekends". The system cuts a text only at its
 * end, and what is then left free of the box would stand as a gap before the end. So the few forms of the name that may
 * just fit are laid out unseen, a line for each, and the longest that does fit is shown.
 */
function PartedName(props: { name: string; parts: NameParts }) {
  const box = signal({ width: 0 });
  // Not at each step while the sidebar is dragged, as every form in question has to be laid out.
  const settled = createResting(box, { firstAtOnce: true });
  const room = () => settled().width;
  const forms = computed(() => (room() === 0 ? null : formsFor(props.name, props.parts, room(), textSize())));
  /** The forms in question as one text, and how wide each of its lines is drawn. */
  const tried = () => forms()?.unsure.join("\n") ?? "";
  const drawn = signal<{ text: string; widths: readonly number[] }>({ text: "", widths: [] });
  const shown = () => {
    const now = forms();
    if (now === null) return props.name;
    if (now.unsure.length === 0) return now.sure;
    const { text, widths } = drawn();
    if (text !== tried() || widths.length !== now.unsure.length) return props.name;
    return now.unsure[widths.findIndex((width) => width + 0.5 <= room())] ?? now.sure;
  };
  return (
    <View class="mr-1.5 min-w-0 flex-1" onLayout={({ bounds }) => box.set({ width: bounds.size.width })}>
      <Cut whole={props.name} shortened={shown() !== props.name} class={nameText}>{shown()}</Cut>
      <If when={tried() !== ""}>
        <Unseen>
          <Text
            class={`absolute w-[2000px] ${nameText}`}
            onTextLayout={({ lines }) => drawn.set({ text: tried(), widths: lines.map(({ bounds }) => bounds.size.width) })}
          >
            {tried()}
          </Text>
        </Unseen>
      </If>
    </View>
  );
}

/** A row's name, or the field that changes it. */
function RowName(props: {
  id: string;
  name: string;
  maxLength: number;
  /** The name in two parts, of which only the first is cut. */
  parts?: NameParts | null;
  rename: (id: string, name: string) => Promise<unknown>;
}) {
  return (
    <If
      when={renamingId() === props.id}
      else={
        <If when={props.parts} else={<Cut class={`mr-1.5 min-w-0 flex-1 ${nameText}`}>{props.name}</Cut>}>
          {(parts) => <PartedName name={props.name} parts={parts()} />}
        </If>
      }
    >
      <RenameField
        name={props.name}
        maxLength={props.maxLength}
        onFinish={(name) => {
          // Return also takes the focus away: only the first of the two counts.
          if (renamingId() !== props.id) return;
          stopRenaming();
          if (name) void props.rename(props.id, name);
        }}
      />
    </If>
  );
}

function SpaceRow(props: { space: Space }) {
  const menuOpen = signal(false);
  return (
    <ContextMenu
      entries={spaceMenu(props.space, "row")}
      trigger={
        <View class="flex-row items-center pl-2 pr-0.5" style={{ height: controlHeight() }}>
          <BaseButton
            accessibilityLabel={`${openSpaces.get().includes(props.space.id) ? "Collapse" : "Expand"} ${props.space.name}`}
            onPress={() => toggleSpace(props.space.id)}
            hitSlop={{ top: 6, bottom: 6, left: 8, right: 4 }}
            class="mr-2 items-center justify-center"
            style={{ width: grown(16), height: grown(16) }}
          >
            <View class={`transition-transform ${turning} group-aria-expanded:rotate-90`}>
              <Icon icon={ChevronRight} size={14} />
            </View>
          </BaseButton>
          <RowName id={props.space.id} name={props.space.name} maxLength={LIMITS.spaceName} rename={renameSpace} />
          <View class={actions(menuOpen())}>
            <IconButton
              size="row"
              icon={Plus}
              label={`New simulation in ${props.space.name}`}
              onPress={() => openNewSimulation(props.space.id)}
            />
            <Menu
              align="end"
              entries={spaceMenu(props.space, "row")}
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
  /** A run without rounds has no ticks, so it keeps a mark, and so does one that is over. */
  const ticking = () => isGoing(props.simulation) && props.simulation.progress.totalRounds > 0;
  const menuOpen = signal(false);
  return (
    <ContextMenu
      entries={simulationMenu(props.simulation, "row")}
      trigger={
        <View class="flex-row items-center pr-0.5" style={{ height: controlHeight(), paddingLeft: 16 + grown(16) }}>
          <View class="mr-[7px]">
            <If when={!ticking()} else={<View class={markSize} />}>
              <StatusDot status={props.simulation.status} endUnsaved={props.simulation.endUnsaved} detail={props.simulation.error} remoteText={props.simulation.remoteText} />
            </If>
          </View>
          <RowName parts={rows.parts(props.simulation.spaceId, props.simulation.name)} id={props.simulation.id} name={props.simulation.name} maxLength={LIMITS.simulationName} rename={renameSimulation} />
          <If when={ticking()}>
            <View class="pl-0.5 pr-1.5">
              <RoundTicks progress={props.simulation.progress} />
            </View>
          </If>
          <If when={unseenNote(props.simulation)}>
            {(note) => (
              <View
                role="image"
                accessibilityLabel={note()}
                tooltip={<Tooltip label={note()} placement="top" />}
                class={`p-1.5 ${menuOpen() ? "hidden" : "group-hover:hidden group-focus-visible:hidden"}`}
              >
                <View class="size-1.5 rounded-full bg-control" />
              </View>
            )}
          </If>
          <View class={actions(menuOpen())}>
            <Menu
              align="end"
              entries={simulationMenu(props.simulation, "row")}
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
  let releaseKeys = (): void => {};
  cleanup(() => releaseKeys());

  const items = computed<TreeItem[]>(() =>
    spaces().map((space) => ({
      id: space.id,
      label: space.name,
      expandable: true,
      children: rows.namesIn(space.id).map(({ id, name }) => ({ id, label: name })),
    })),
  );
  const selected = computed<string | null>(() => {
    const now = route();
    if (now.page === "space") return now.spaceId;
    return currentSimulation()?.id ?? null;
  });

  // Scroll to the simulation on screen when something else opened it: a search, a new one.
  effect(() => {
    const now = route();
    if (now.page === "simulation") untracked(() => tree?.revealItem(now.simulationId));
  });

  const renameSelected = (): void => {
    const id = selected();
    if (id !== null) startRenaming(id);
  };

  return (
    <View
      class="flex-1 self-stretch"
      onFocusIn={() => {
        releaseKeys();
        // Return names a space as it does a simulation, where the tree would toggle it. Space and the arrows do.
        releaseKeys = keymap.bind({ enter: renameSelected, f2: renameSelected }, { when: "notEditing", overFocused: true });
      }}
      onFocusOut={() => releaseKeys()}
    >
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
          // The tree hears its arrows before anything around it does.
          goByFocus();
          justShown = id;
          setTimeout(() => (justShown = null), 0);
          if (spaces().some((space) => space.id === id)) openSpace(id);
          else openSimulation(id);
        }}
        onAction={({ id }) => {
          if (renamingId() === null) startRenaming(id);
        }}
        accessibilityLabel="Spaces"
        class="flex-1 self-stretch"
        listClass="px-2 pb-2"
        itemClass={`mb-0.5 ${rowSurface}`}
        itemStyle={{ height: controlHeight() }}
        renderItem={(entry) => {
          const space = () => rows.space(entry.id);
          const simulation = () => rows.simulation(entry.id);
          return (
            <>
              <If when={space()}>{(shown) => <SpaceRow space={shown()} />}</If>
              <If when={simulation()}>{(shown) => <SimulationRow simulation={shown()} />}</If>
            </>
          );
        }}
      />
    </View>
  );
}
