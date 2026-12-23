import { signal, Text, View, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Ellipsis, Minus } from "nsh-icon-lucide";
import type { Results, Simulation } from "../../../api/types";
import { ContextMenu, Icon, Menu, type MenuEntry, Tooltip } from "../../../ui";
import { focusRing } from "../../../ui/styles";
import type { RunStore } from "../run-store";
import { Face } from "./faces";
import { isPresent, kindName, moveWidget, removeWidget, resizeWidget, sizeNames, sizesOf, type Widget, widgetId } from "./layout";
import { changeLayout, editing, layout, setEditing } from "./layout-store";
import { PADDING, TITLE_GAP, TITLE_HEIGHT } from "./parts";
import { isMissing, noOutcome, readingOf, spoken } from "./readings";
import { Cut } from "../../../viz/Cut";

/** What a widget is called on the dashboard: one that shows a single outcome has that outcome's question. */
export function titleOf(widget: Widget, results: Results | null): string {
  const decision = widget.kind === "decisions" && widget.outcome !== null ? results?.decisions[widget.outcome] : undefined;
  if (decision) return decision.prompt;
  // The full name does not fit into one unit.
  return widget.kind === "voices" && widget.size === "small" ? "Leading voice" : kindName(widget.kind);
}

/** Everything that can be done with a widget. */
function menuOf(widget: Widget): MenuEntry[] {
  const id = widgetId(widget);
  const all = layout() ?? [];
  const at = all.findIndex((one) => widgetId(one) === id);
  const sizes = sizesOf(widget);
  const move = (step: -1 | 1) => () => {
    const target = widgetId(all[at + step]);
    changeLayout((now) => moveWidget(now, id, target, step < 0 ? "before" : "after"));
  };
  const entries: MenuEntry[] = [];
  if (sizes.length > 1) {
    for (const size of sizes) {
      entries.push({
        label: sizeNames[size],
        checked: size === widget.size,
        onSelect: () => changeLayout((now) => resizeWidget(now, id, size)),
      });
    }
    entries.push("separator");
  }
  entries.push(
    { label: "Move Earlier", disabled: at <= 0, onSelect: move(-1) },
    { label: "Move Later", disabled: at < 0 || at === all.length - 1, onSelect: move(1) },
    { label: "Remove Widget", onSelect: () => changeLayout((now) => removeWidget(now, id)) },
  );
  if (!editing()) entries.push("separator", { label: "Edit Widgets", onSelect: () => setEditing(true) });
  return entries;
}

/** One widget: a card that opens its detail, with a menu, and in edit mode a button that removes it. */
export function WidgetCard(props: {
  widget: Widget;
  simulation: Simulation;
  results: Results | null;
  run: RunStore;
  frame: { left: number; top: number; width: number; height: number };
  onOpen: () => void;
  ref?: (view: ViewRef) => void;
}) {
  /** Where a widget that is dragged over this one would go. */
  const landing = signal<"before" | "after" | null>(null);
  const id = widgetId(props.widget);
  const title = () => titleOf(props.widget, props.results);
  const absent = () => props.results !== null && !isPresent(props.widget, props.results.decisions.length);
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const tooltip = () => {
    const now = reading();
    return props.widget.size === "small" && !isMissing(now) ? now.tooltip : undefined;
  };
  const room = () => ({
    width: props.frame.width - PADDING * 2 - 2,
    height: props.frame.height - PADDING * 2 - TITLE_HEIGHT - TITLE_GAP - 2,
  });
  const side = (x: number, width: number) => (x > width / 2 ? "after" : "before") as "before" | "after";
  return (
    <ContextMenu
      entries={menuOf(props.widget)}
      trigger={
        <View
          ref={props.ref}
          testID={`widget-${id}`}
          class="group absolute data-dragging:opacity-40"
          style={props.frame}
          dragValue={editing() ? id : undefined}
          dragPreview={
            <View class="rounded-(--radius-control) border border-border bg-popover px-3 py-2">
              <Text class="text-sm font-medium text-popover-foreground">{title()}</Text>
            </View>
          }
          canDrop={(value) => editing() && typeof value === "string" && value !== id}
          onDragOver={({ x, width }) => landing.set(side(x, width))}
          onDragLeave={() => landing.set(null)}
          onDrop={({ value, x, width }) => {
            landing.set(null);
            changeLayout((now) => moveWidget(now, value as string, id, side(x, width)));
          }}
        >
          <If when={landing() !== null}>
            <View class={`absolute inset-y-2 w-1 rounded-full bg-primary ${landing() === "before" ? "-left-2.5" : "-right-2.5"}`} />
          </If>
          <If when={editing()}>
            <BaseButton
              testID={`remove-${id}`}
              accessibilityLabel={`Remove ${title()}`}
              tooltip={<Tooltip label="Remove widget" />}
              onPress={() => changeLayout((now) => removeWidget(now, id))}
              class={`absolute -left-2 -top-2 z-10 size-6 items-center justify-center rounded-full border border-border bg-secondary hover:bg-secondary-hover active:bg-secondary-active ${focusRing}`}
            >
              <Icon icon={Minus} size={14} class="text-foreground" />
            </BaseButton>
          </If>
          <BaseButton
            testID={`open-${id}`}
            accessibilityLabel={`${title()}, ${absent() ? noOutcome(props.widget.outcome!) : spokenFor(props.widget, reading())}`}
            disabled={editing()}
            onPress={() => props.onOpen()}
            tooltip={tooltip() ? <Tooltip label={tooltip()!} placement="top" /> : undefined}
            class={`flex-1 rounded-[16px] border border-border bg-card hover:border-tick ${editing() ? "border-tick" : ""} ${focusRing}`}
            style={{ padding: PADDING, gap: TITLE_GAP }}
          >
            <Cut class="text-[12px] font-semibold leading-[15px] text-muted-foreground">{title()}</Cut>
            <If
              when={absent()}
              else={
                <Face widget={props.widget} simulation={props.simulation} results={props.results} run={props.run} room={room()} />
              }
            >
              <View class="flex-1 justify-end opacity-60">
                <Text class="text-sm leading-[18px] text-muted-foreground">{noOutcome(props.widget.outcome!)}</Text>
              </View>
            </If>
          </BaseButton>
          <View class="absolute right-2 top-2">
            <Menu
              align="end"
              entries={menuOf(props.widget)}
              trigger={
                <BaseButton
                  testID={`more-${id}`}
                  hasPopup
                  accessibilityLabel={`More for ${title()}`}
                  tooltip={<Tooltip label="More" />}
                  class={`size-6 items-center justify-center rounded-(--radius-control) bg-card opacity-0 group-hover:opacity-100 focus-visible:opacity-100 aria-expanded:opacity-100 hover:bg-secondary active:bg-secondary-active ${focusRing}`}
                >
                  <Icon icon={Ellipsis} class="text-muted-foreground" />
                </BaseButton>
              }
            />
          </View>
        </View>
      }
    />
  );
}

const spokenFor = (widget: Widget, reading: ReturnType<typeof readingOf>): string =>
  widget.kind === "report" || widget.kind === "posts" || (widget.kind === "decisions" && widget.outcome === null)
    ? "open for more"
    : spoken(reading);
