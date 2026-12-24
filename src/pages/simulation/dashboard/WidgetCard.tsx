import { signal, Text, View, type ViewRef } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Ellipsis, Minus } from "nsh-icon-lucide";
import type { Results, Simulation } from "../../../api/types";
import { captionSize, captionText, ContextMenu, CornerButton, Cut, focusRing, grown, Icon, Menu, type MenuEntry, safeWidth, Tooltip } from "../../../ui";
import { leftOutSentence } from "../../../viz/format";
import type { RunStore } from "../run-store";
import { readDecision } from "../words/decisions";
import { lackOf } from "../words/lacks";
import { isMissing, spoken } from "../words/reading";
import { readingOf } from "../words/readings";
import { Face } from "./faces";
import { kindName, moveWidget, removeWidget, resizeWidget, sizeNames, sizesOf, type Widget, widgetId } from "./layout";
import { changeLayout, editing, setEditing } from "./layout-store";
import { PADDING, TITLE_GAP, titleLine, widgetCorner } from "./parts";

/** What a widget is called on the dashboard: one that shows a single outcome has that outcome's question. */
export function titleOf(widget: Widget, results: Results | null): string {
  const decision = widget.kind === "decisions" && widget.outcome !== null ? results?.decisions[widget.outcome] : undefined;
  return decision?.prompt ?? kindName(widget.kind);
}

/** The width inside a widget's edge. */
const innerWidth = (width: number): number => width - PADDING * 2 - 2;

/** Where a widget went, as in "Tone, 4 of 11". */
const movedText = (title: string, at: number, order: readonly string[]): string => `${title}, ${at + 1} of ${order.length}`;
const removedText = (title: string): string => `Removed: ${title}`;

/** Kept free beside a title, for the button that opens the menu. */
const MORE_ROOM = 20;
/** How many lines a title takes. A question gives its answers their meaning, so it may take a second one. */
export const titleLines = (title: string, width: number): number => (safeWidth(title, captionSize()) > innerWidth(width) - grown(MORE_ROOM) ? 2 : 1);

/** The parts of a widget that can have the focus. */
export type WidgetPart = "open" | "more" | "remove";

/** Everything that can be done with a widget called `title`, among those on screen in `order`. `onGone` hears first when that takes away the button that opened this. */
function menuOf(widget: Widget, title: string, order: readonly string[], onGone: (part: WidgetPart, to: "self" | "next") => void): MenuEntry[] {
  const id = widgetId(widget);
  const at = order.indexOf(id);
  const sizes = sizesOf(widget);
  const move = (step: -1 | 1) => () => {
    onGone("more", "self");
    changeLayout(id, (now) => moveWidget(now, id, order[at + step], step < 0 ? "before" : "after"), () => movedText(title, at + step, order));
  };
  const entries: MenuEntry[] = [];
  if (sizes.length > 1) {
    for (const size of sizes) {
      entries.push({
        label: sizeNames[size],
        checked: size === widget.size,
        onSelect: () => {
          if (size === widget.size) return;
          onGone("more", "self");
          changeLayout(id, (now) => resizeWidget(now, id, size), () => `${title} is now ${sizeNames[size].toLowerCase()}`);
        },
      });
    }
    entries.push("separator");
  }
  entries.push(
    { label: "Move Earlier", disabled: at <= 0, onSelect: move(-1) },
    { label: "Move Later", disabled: at < 0 || at === order.length - 1, onSelect: move(1) },
    {
      label: "Remove Widget",
      onSelect: () => {
        onGone("more", "next");
        changeLayout(id, (now) => removeWidget(now, id), () => removedText(title));
      },
    },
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
  /** The widgets on screen by their ids, in order. */
  order: readonly string[];
  /** The lines of the longest title over a figure in its row. */
  rowLines: number;
  onOpen: () => void;
  ref?: (view: ViewRef) => void;
  /** Given each of the parts that can have the focus. */
  onPart: (part: WidgetPart, view: ViewRef) => void;
  /** Called before a change that removes the part with the focus, with where the focus belongs: here again, or on the next widget. */
  onGone: (part: WidgetPart, to: "self" | "next") => void;
}) {
  /** Where a widget that is dragged over this one would go. */
  const landing = signal<"before" | "after" | null>(null);
  const id = widgetId(props.widget);
  const title = () => titleOf(props.widget, props.results);
  /** Said when the simulation can never have what the widget shows. */
  const absent = () => {
    const lack = lackOf(props.widget, props.simulation);
    return lack === null ? null : `This simulation has ${lack}`;
  };
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const tooltip = () => {
    const now = reading();
    return props.widget.size === "small" && !isMissing(now) ? now.tooltip : undefined;
  };
  const lines = () => titleLines(title(), props.frame.width);
  const room = () => ({
    width: innerWidth(props.frame.width),
    height: props.frame.height - PADDING * 2 - titleLine() * lines() - TITLE_GAP - 2,
  });
  const drop = () => Math.max(0, props.rowLines - lines()) * titleLine();
  const side = (x: number, width: number) => (x > width / 2 ? "after" : "before") as "before" | "after";
  return (
    <ContextMenu
      entries={menuOf(props.widget, title(), props.order, props.onGone)}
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
            changeLayout(
              id,
              (now) => moveWidget(now, value as string, id, side(x, width)),
              (next) => {
                const at = next.findIndex((one) => widgetId(one) === value);
                return movedText(titleOf(next[at], props.results), at, next.map(widgetId));
              },
            );
          }}
        >
          <If when={landing() !== null}>
            <View class={`absolute inset-y-2 w-1 rounded-full bg-control ${landing() === "before" ? "-left-2.5" : "-right-2.5"}`} />
          </If>
          <If when={editing()}>
            <CornerButton
              ref={(view) => props.onPart("remove", view)}
              testID={`remove-${id}`}
              label="Remove widget"
              spokenLabel={`Remove ${title()}`}
              onPress={() => {
                props.onGone("remove", "next");
                changeLayout(id, (now) => removeWidget(now, id), () => removedText(title()));
              }}
              class="absolute -left-2 -top-2 z-10 rounded-full border border-border bg-secondary hover:bg-secondary-hover active:bg-secondary-active"
            >
              <Icon icon={Minus} size={14} class="text-foreground" />
            </CornerButton>
          </If>
          <BaseButton
            ref={(view: ViewRef) => props.onPart("open", view)}
            testID={`open-${id}`}
            accessibilityLabel={`${title()}, ${absent() ?? spokenFor(props.widget, reading(), props.simulation, props.results)}`}
            disabled={editing()}
            onPress={() => props.onOpen()}
            tooltip={tooltip() ? <Tooltip label={tooltip() ?? ""} placement="top" /> : undefined}
            class={`flex-1 ${widgetCorner} border border-border bg-card hover:border-tick ${editing() ? "border-tick" : ""} ${focusRing}`}
            style={{ padding: PADDING, gap: TITLE_GAP }}
          >
            <View style={{ paddingRight: MORE_ROOM }}>
              <Cut class={`${captionText} font-semibold text-muted-foreground`} lines={lines()}>{title()}</Cut>
            </View>
            <If
              when={absent()}
              else={
                <Face widget={props.widget} simulation={props.simulation} results={props.results} run={props.run} room={room()} drop={drop()} />
              }
            >
              {(sentence) => (
                <View class="flex-1 justify-end">
                  <Text class="text-sm text-muted-foreground">{sentence()}</Text>
                </View>
              )}
            </If>
          </BaseButton>
          <View class="absolute right-2 top-2">
            <Menu
              align="end"
              entries={menuOf(props.widget, title(), props.order, props.onGone)}
              trigger={
                <CornerButton
                  ref={(view) => props.onPart("more", view)}
                  testID={`more-${id}`}
                  hasPopup
                  label="More"
                  spokenLabel={`More for ${title()}`}
                  class="rounded-(--radius-control) bg-card opacity-0 group-hover:opacity-100 focus-visible:opacity-100 aria-expanded:opacity-100 hover:bg-secondary active:bg-secondary-active"
                >
                  <Icon icon={Ellipsis} class="text-muted-foreground" />
                </CornerButton>
              }
            />
          </View>
        </View>
      }
    />
  );
}

/** What a widget says when it is not seen. */
function spokenFor(widget: Widget, reading: ReturnType<typeof readingOf>, simulation: Simulation, results: Results | null): string {
  if (widget.kind === "report" || widget.kind === "posts") return "open for more";
  if (widget.kind !== "decisions" || widget.outcome !== null) return spoken(reading);
  // The questions that somebody is missing from are the ones to hear about before opening it.
  const missing = (results?.decisions ?? []).flatMap((decision) => {
    const one = readDecision(decision, simulation.status === "running");
    return one.responses ? [`${one.responses.inDoubt ? "Be careful. " : ""}${decision.prompt} ${leftOutSentence(one.responses)}`] : [];
  });
  return ["open for more", ...missing].join(". ");
}
