import { signal, Text, View, type ViewRef } from "nsh";
import { Button as BaseButton, type ButtonProps } from "nsh/base";
import { Ellipsis, Minus } from "nsh-icon-lucide";
import type { Results, Simulation } from "../../../api/types";
import { captionText, ContextMenu, Icon, Menu, type MenuEntry, Tooltip } from "../../../ui";
import { focusRing } from "../../../ui/styles";
import { Cut, safeWidth } from "../../../viz/Cut";
import { leftOutSentence } from "../../../viz/format";
import type { RunStore } from "../run-store";
import { noOutcome, readDecision } from "../words/decisions";
import { isMissing, spoken } from "../words/reading";
import { readingOf } from "../words/readings";
import { Face } from "./faces";
import { isPresent, kindName, moveWidget, removeWidget, resizeWidget, sizeNames, sizesOf, type Widget, widgetId } from "./layout";
import { changeLayout, editing, layout, setEditing } from "./layout-store";
import { PADDING, TITLE_GAP, TITLE_HEIGHT, widgetCorner } from "./parts";

/** What a widget is called on the dashboard: one that shows a single outcome has that outcome's question. */
export function titleOf(widget: Widget, results: Results | null): string {
  const decision = widget.kind === "decisions" && widget.outcome !== null ? results?.decisions[widget.outcome] : undefined;
  return decision?.prompt ?? kindName(widget.kind);
}

/** The width inside a widget's edge. */
const innerWidth = (width: number): number => width - PADDING * 2 - 2;

/** How many lines a title takes. A question gives its answers their meaning, so it may take a second one. */
export const titleLines = (title: string, width: number): number => (safeWidth(title, 12) > innerWidth(width) ? 2 : 1);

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

/** A button on a corner of a widget. Its words are a tooltip, and name the widget when they are read aloud. */
function CornerButton(props: Pick<ButtonProps, "testID" | "hasPopup" | "onPress" | "children"> & { label: string; spokenLabel: string; class: string }) {
  return (
    <BaseButton
      testID={props.testID}
      hasPopup={props.hasPopup}
      accessibilityLabel={props.spokenLabel}
      tooltip={<Tooltip label={props.label} />}
      onPress={() => props.onPress?.()}
      class={`size-6 items-center justify-center ${props.class} ${focusRing}`}
    >
      {props.children}
    </BaseButton>
  );
}

/** One widget: a card that opens its detail, with a menu, and in edit mode a button that removes it. */
export function WidgetCard(props: {
  widget: Widget;
  simulation: Simulation;
  results: Results | null;
  run: RunStore;
  frame: { left: number; top: number; width: number; height: number };
  /** The lines of the longest title over a figure in its row. */
  rowLines: number;
  onOpen: () => void;
  ref?: (view: ViewRef) => void;
}) {
  /** Where a widget that is dragged over this one would go. */
  const landing = signal<"before" | "after" | null>(null);
  const id = widgetId(props.widget);
  const title = () => titleOf(props.widget, props.results);
  /** Said when the simulation has no such outcome. */
  const absent = () => {
    const { widget, results } = props;
    return widget.outcome !== null && results && !isPresent(widget, results.decisions.length) ? noOutcome(widget.outcome) : null;
  };
  const reading = () => readingOf(props.widget, props.simulation, props.results);
  const tooltip = () => {
    const now = reading();
    return props.widget.size === "small" && !isMissing(now) ? now.tooltip : undefined;
  };
  const lines = () => titleLines(title(), props.frame.width);
  const room = () => ({
    width: innerWidth(props.frame.width),
    height: props.frame.height - PADDING * 2 - TITLE_HEIGHT * lines() - TITLE_GAP - 2,
  });
  const drop = () => Math.max(0, props.rowLines - lines()) * TITLE_HEIGHT;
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
            <CornerButton
              testID={`remove-${id}`}
              label="Remove widget"
              spokenLabel={`Remove ${title()}`}
              onPress={() => changeLayout((now) => removeWidget(now, id))}
              class="absolute -left-2 -top-2 z-10 rounded-full border border-border bg-secondary hover:bg-secondary-hover active:bg-secondary-active"
            >
              <Icon icon={Minus} size={14} class="text-foreground" />
            </CornerButton>
          </If>
          <BaseButton
            testID={`open-${id}`}
            accessibilityLabel={`${title()}, ${absent() ?? spokenFor(props.widget, reading(), props.simulation, props.results)}`}
            disabled={editing()}
            onPress={() => props.onOpen()}
            tooltip={tooltip() ? <Tooltip label={tooltip() ?? ""} placement="top" /> : undefined}
            class={`flex-1 ${widgetCorner} border border-border bg-card hover:border-tick ${editing() ? "border-tick" : ""} ${focusRing}`}
            style={{ padding: PADDING, gap: TITLE_GAP }}
          >
            <Cut class={`${captionText} font-semibold text-muted-foreground`} lines={lines()}>{title()}</Cut>
            <If
              when={absent()}
              else={
                <Face widget={props.widget} simulation={props.simulation} results={props.results} run={props.run} room={room()} drop={drop()} />
              }
            >
              {(sentence) => (
                <View class="flex-1 justify-end opacity-60">
                  <Text class="text-sm text-muted-foreground">{sentence()}</Text>
                </View>
              )}
            </If>
          </BaseButton>
          <View class="absolute right-2 top-2">
            <Menu
              align="end"
              entries={menuOf(props.widget)}
              trigger={
                <CornerButton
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
