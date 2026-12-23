import { Text, type JSX } from "nsh";
import { ContextMenu as BaseContextMenu, Menu as BaseMenu, MenuItem, MenuSeparator, Submenu } from "nsh/base";
import { ChevronRight } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { Keycap } from "./keycap";
import { popupHidden, popupRow, popupSurface } from "./styles";

/** An action of a menu, or a line between groups of them. */
export type MenuEntry =
  | { label: string; onSelect: () => void; shortcut?: string; destructive?: boolean; disabled?: boolean }
  | { label: string; submenu: MenuEntry[]; disabled?: boolean }
  | "separator";

function Entries(props: { entries: MenuEntry[] }) {
  return (
    <Each of={props.entries}>
      {(entry) => {
        const item = entry();
        if (item === "separator") return <MenuSeparator class="mx-2 my-1 h-px bg-border" />;
        if ("submenu" in item) {
          return (
            <Submenu
              offset={4}
              disabled={item.disabled}
              trigger={
                <MenuItem disabled={item.disabled} class={popupRow}>
                  <Text class="flex-1 text-sm text-popover-foreground">{item.label}</Text>
                  <Icon icon={ChevronRight} size={14} />
                </MenuItem>
              }
            >
              <Entries entries={item.submenu} />
            </Submenu>
          );
        }
        return (
          <MenuItem
            destructive={item.destructive}
            disabled={item.disabled}
            onSelect={item.onSelect}
            class={popupRow}
          >
            <Text
              class="flex-1 text-sm text-popover-foreground group-data-destructive:text-destructive"
              style={{ numberOfLines: 1 }}
            >
              {item.label}
            </Text>
            <If when={!!item.shortcut}>
              <Keycap keys={item.shortcut!} />
            </If>
          </MenuItem>
        );
      }}
    </Each>
  );
}

/** A menu `trigger` opens. */
export function Menu(props: {
  trigger: JSX.Element;
  entries: MenuEntry[];
  align?: "start" | "end";
  onOpenChange?: (open: boolean) => void;
}) {
  return (
    <BaseMenu
      presentation="popover"
      align={props.align ?? "start"}
      offset={4}
      margin={8}
      popupClass={popupSurface}
      popupStartingClass={popupHidden}
      popupEndingClass={popupHidden}
      onOpenChange={({ open }) => props.onOpenChange?.(open)}
      trigger={props.trigger}
    >
      <Entries entries={props.entries} />
    </BaseMenu>
  );
}

/** The same menu on a right click on `trigger`. */
export function ContextMenu(props: { trigger: JSX.Element; entries: MenuEntry[] }) {
  return (
    <BaseContextMenu
      presentation="popover"
      closeOnPressOutside={false}
      margin={8}
      popupClass={popupSurface}
      popupStartingClass={popupHidden}
      popupEndingClass={popupHidden}
      trigger={props.trigger}
    >
      <Entries entries={props.entries} />
    </BaseContextMenu>
  );
}
