import { signal, Text, View, type JSX } from "nsh";
import { ContextMenu as BaseContextMenu, Menu as BaseMenu, MenuItem, MenuSeparator, Submenu } from "nsh/base";
import { Check, ChevronRight } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { Keycap } from "./keycap";
import { menuInk, menuRow, openMenuRow, popupHidden, popupSurface } from "./styles";
import { controlHeight, grown } from "./text-size";
import { MenuOpen } from "./tooltip";

/** An action of a menu, or a line between groups of them. */
export type MenuEntry =
  | {
      label: string;
      onSelect: () => void;
      shortcut?: string;
      destructive?: boolean;
      disabled?: boolean;
      /** Set, on or off, for a setting the menu shows: a check mark leads it while on. */
      checked?: boolean;
    }
  | { label: string; submenu: MenuEntry[]; disabled?: boolean }
  | "separator";

/** The width of a check mark, which every entry of a menu with a checkable one leaves free. */
const markColumn = "shrink-0 items-center justify-center";
const markColumnSize = () => ({ width: grown(16), height: grown(16) });

/**
 * What a menu holds. A closing menu fades out, and for that time it is only a picture: the runtime gives it no
 * presses, and nothing in it is read out or can be found, however long the fade takes.
 */
function Entries(props: { entries: MenuEntry[]; closing: boolean }) {
  const checkable = () => props.entries.some((one) => typeof one === "object" && "checked" in one && one.checked !== undefined);
  const column = () => (
    <If when={checkable()}>
      <View class={markColumn} style={markColumnSize()} />
    </If>
  );
  return (
    <View
      accessibilityElementsHidden={props.closing}
      importantForAccessibility={props.closing ? "no-hide-descendants" : "auto"}
    >
      <Each of={props.entries}>
        {(entry) => {
          const item = entry();
          if (item === "separator") return <MenuSeparator class="mx-2 my-1 h-px bg-border" />;
          if ("submenu" in item) {
            const closing = signal(false);
            const shown = signal(false);
            return (
              <Submenu
                offset={4}
                disabled={item.disabled}
                onOpenChange={({ open }) => {
                  closing.set(!open);
                  shown.set(open);
                }}
                trigger={
                  <MenuItem disabled={item.disabled} class={shown() ? openMenuRow : menuRow} style={{ height: controlHeight() }}>
                    {column()}
                    <Text class={`flex-1 text-sm text-popover-foreground ${menuInk}`}>{item.label}</Text>
                    <Icon icon={ChevronRight} size={14} class={`text-muted-foreground ${menuInk}`} />
                  </MenuItem>
                }
              >
                <Entries entries={item.submenu} closing={props.closing || closing()} />
              </Submenu>
            );
          }
          return (
            <MenuItem
              destructive={item.destructive}
              disabled={item.disabled}
              onSelect={item.onSelect}
              checked={item.checked}
              indicatorClass={item.checked === undefined ? undefined : "shrink-0"}
              indicator={
                item.checked === undefined ? undefined : (
                  <View class={`${markColumn} opacity-0 group-checked:opacity-100`} style={markColumnSize()}>
                    <Icon icon={Check} size={14} class={`text-popover-foreground ${menuInk}`} />
                  </View>
                )
              }
              class={menuRow}
              style={{ height: controlHeight() }}
            >
              <If when={item.checked === undefined}>{column()}</If>
              <Text
                class={`flex-1 text-sm ${item.destructive ? "text-destructive" : "text-popover-foreground"} ${menuInk}`}
                style={{ numberOfLines: 1 }}
              >
                {item.label}
              </Text>
              <If when={item.shortcut}>{(keys) => <Keycap keys={keys()} class={`text-subtle-foreground ${menuInk}`} />}</If>
            </MenuItem>
          );
        }}
      </Each>
    </View>
  );
}

/** A menu `trigger` opens. */
export function Menu(props: {
  trigger: JSX.Element;
  entries: MenuEntry[];
  align?: "start" | "end";
  onOpenChange?: (open: boolean) => void;
}) {
  const closing = signal(false);
  const shown = signal(false);
  return (
    <MenuOpen.Provider value={shown}>
      <BaseMenu
      presentation="popover"
      align={props.align ?? "start"}
      offset={4}
      margin={8}
      popupClass={popupSurface}
      popupStartingClass={popupHidden}
      popupEndingClass={popupHidden}
      onOpenChange={({ open }) => {
        closing.set(!open);
        shown.set(open);
        props.onOpenChange?.(open);
      }}
      trigger={props.trigger}
    >
      <Entries entries={props.entries} closing={closing()} />
    </BaseMenu>
    </MenuOpen.Provider>
  );
}

/** The same menu on a right click on `trigger`. */
export function ContextMenu(props: { trigger: JSX.Element; entries: MenuEntry[] }) {
  const closing = signal(false);
  return (
    <BaseContextMenu
      presentation="popover"
      // A right click on another row opens that row's menu. In this mode the runtime's own component
      // writes a signal in an effect as the menu opens, and says so in the log of a debug build.
      closeOnPressOutside={false}
      margin={8}
      popupClass={popupSurface}
      popupStartingClass={popupHidden}
      popupEndingClass={popupHidden}
      onOpenChange={({ open }) => closing.set(!open)}
      trigger={props.trigger}
    >
      <Entries entries={props.entries} closing={closing()} />
    </BaseContextMenu>
  );
}
