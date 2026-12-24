import { cleanup, computed, effect, signal, Text, untracked, View, type ViewRef } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { Button, captionText, grown, Spoken } from "../../../ui";
import type { RunStore } from "../run-store";
import { inList } from "../../../viz/format";
import { lackOf, leftOutWidgets } from "../words/lacks";
import { isSpare, isToCome, whyNothing } from "../words/readings";
import { UndoKeys } from "./EditBar";
import { Gallery } from "./Gallery";
import { columnsFor, GAP, kindName, MIN_UNIT, place, spanOf, type Widget, widgetId, type WidgetSize } from "./layout";
import { announcement, arranged, canRedo, canUndo, editing, followDashboard, keepArranged, layout, setColumns, setEditing } from "./layout-store";
import { revealSoon } from "./reveal";
import { titleLines, titleOf, WidgetCard, type WidgetPart } from "./WidgetCard";
import { WidgetDetail } from "./WidgetDetail";

/** Whether a widget that takes one row begins with a figure: every small one, and a scale. */
const hasFigure = ({ kind, size, outcome }: Widget, results: Results): boolean =>
  size === "small" || (size === "medium" && kind === "decisions" && outcome !== null && results.decisions[outcome]?.kind === "scale");

/** How far down a widget begins that no bar covers. */
const TOOLBARS = 44;

/** The widgets of a simulation on a grid of squares, and those that can be added to it. */
export function Dashboard(props: {
  simulation: Simulation;
  results: Results;
  run: RunStore;
  onShowPosts: (themeId: string) => void;
  onShowPerson: (agentId: string) => void;
  /** Given what brings the widgets to add into view, each time edit mode begins. */
  onGallery: (show: () => void) => void;
}) {
  const width = signal(0);
  const opened = signal<Widget | null>(null);
  /** A widget that was added and has yet to be brought into view. */
  let added: string | null = null;
  cleanup(() => {
    // The cleanup may run while a page is being drawn, where writing a signal is not allowed.
    if (editing()) setTimeout(() => setEditing(false), 0);
  });

  /** Whether the run went on while this page was open. What it shows then stays where it is. */
  const watched = untracked(() => props.simulation.status === "running");
  /** Why this simulation will never fill a widget, or `null`. */
  const neverFor = (widget: Widget) => {
    if (watched && widget.kind === "report") return null;
    return lackOf(widget, props.simulation) ?? whyNothing(widget, props.simulation, props.results);
  };
  const isLater = (widget: Widget) => neverFor(widget) === null && isToCome(widget, props.simulation, props.results);
  /** Whether a widget has no place on the page: its data is not there yet, or will never be. */
  const isLeftOut = (widget: Widget) => neverFor(widget) !== null || isLater(widget);
  /** The size a widget is drawn at whatever size it has: small where one sentence is all it says, and one row for a chart of one point. */
  const fixedSize = (widget: Widget): WidgetSize | null => {
    if (isLeftOut(widget)) return null;
    if (isSpare(widget, props.simulation, props.results)) return "small";
    const toGrow = props.simulation.status === "running" && props.simulation.config.rounds > 0;
    return widget.kind === "opinion" && props.results.opinion.length < 2 && !toGrow ? "medium" : null;
  };
  // The arrangement follows what these leave out. A signal is not written while a page is being drawn.
  let unfollow: (() => void) | null = null;
  const start = setTimeout(() => {
    unfollow = followDashboard((widgets) => ({
      drawn: Object.fromEntries(widgets.map((widget) => [widget.kind, fixedSize(widget)]).filter(([, size]) => size !== null)),
      gone: widgets.filter(isLeftOut).map(widgetId),
    }), focusWidget);
  }, 0);
  cleanup(() => {
    clearTimeout(start);
    setTimeout(() => unfollow?.(), 0);
  });
  // What the page shows is kept once it is on screen, so that what comes later follows it.
  effect(() => {
    arranged();
    setTimeout(keepArranged, 0);
  });
  // Every widget asks for these, so they are worked out once for all.
  const shown = computed(() =>
    (layout() ?? [])
      .filter((widget) => editing() || !isLeftOut(widget))
      .map((widget): Widget => ({ ...widget, size: fixedSize(widget) ?? widget.size })),
  );
  /** What the page leaves out, and why. Edit mode has every widget, each with its reason. */
  const notes = () => {
    if (editing()) return [];
    const all = layout() ?? [];
    const never = all.flatMap((widget) => {
      const lack = neverFor(widget);
      return lack === null ? [] : [{ name: kindName(widget.kind), lack }];
    });
    const later = all.filter(isLater);
    return [
      later.length > 0 ? `No data yet: ${inList(later.map(({ kind }) => kindName(kind)))}` : "",
      leftOutWidgets(never),
    ].filter(Boolean);
  };
  const grid = computed(() => {
    const { columns, unit } = columnsFor(width(), grown(MIN_UNIT));
    const { places, rows } = place(shown().map(({ size }) => size), columns);
    const along = (units: number) => units * unit + (units - 1) * GAP;
    // Figures stand level along a row, so a question on two lines moves its neighbours' figures down with its own.
    const linesOf = new Map<number, number>();
    shown().forEach((widget, index) => {
      if (!hasFigure(widget, props.results)) return;
      const { row } = places[index];
      const lines = titleLines(titleOf(widget, props.results), along(spanOf(widget.size).columns));
      linesOf.set(row, Math.max(linesOf.get(row) ?? 1, lines));
    });
    return {
      height: Math.max(0, along(rows)),
      frames: new Map(
        shown().map((widget, index) => {
          const span = spanOf(widget.size);
          const { column, row } = places[index];
          return [
            widgetId(widget),
            {
              frame: { left: column * (unit + GAP), top: row * (unit + GAP), width: along(span.columns), height: along(span.rows) },
              lines: widget.size === "large" ? 1 : (linesOf.get(row) ?? 1),
            },
          ];
        }),
      ),
    };
  });
  const parts = new Map<string, ViewRef>();
  let showGallery = (): void => {};
  /** Puts the focus on a part of a widget once the change under way is on screen. */
  const focusOn = (id: string, part: WidgetPart) => setTimeout(() => parts.get(`${id}/${part}`)?.focus(), 0);
  /** The focus goes to the widget that takes the place of `id`, else to the one before it, and to the gallery when none is left. */
  const focusAfter = (id: string, part: WidgetPart, to: "self" | "next") => {
    if (to === "self") return void focusOn(id, part);
    const order = shown().map(widgetId);
    const at = order.indexOf(id);
    const next = order[at + 1] ?? order[at - 1];
    if (next) focusOn(next, part);
    else if (editing()) setTimeout(() => showGallery(), 0);
  };
  /** Ending edit mode takes its buttons away. The focus goes to the first widget in view, so that the page stays where it is. */
  const focusInView = async () => {
    for (const widget of shown()) {
      const view = parts.get(`${widgetId(widget)}/open`);
      const place = await view?.measure();
      if (place && place.pagePosition.y >= TOOLBARS) return view?.focus();
    }
  };
  /** The focus goes to a widget after its change was taken back or its message closed, and to one in view when it is not there. */
  const focusWidget = (id: string | null) =>
    setTimeout(() => {
      if (id !== null && shown().some((widget) => widgetId(widget) === id)) parts.get(`${id}/open`)?.focus();
      else void focusInView();
    }, 0);
  let wasEditing = false;
  effect(() => {
    const now = editing();
    if (wasEditing && !now) setTimeout(() => void focusInView(), 0);
    wasEditing = now;
  });
  const reveal = (id: string) => (view: ViewRef) => {
    if (added !== id) return;
    added = null;
    revealSoon(() => view);
  };
  return (
    <View class="gap-4">
      <View
        testID="widget-grid"
        style={{ height: grid().height }}
        onLayout={({ bounds }) => {
          width.set(bounds.size.width);
          setColumns(columnsFor(bounds.size.width, grown(MIN_UNIT)).columns);
        }}
      >
        <If when={width() > 0}>
          {/* What a widget draws follows from its size, so one that takes another size is drawn anew. */}
          <Each of={shown()} key={(widget) => `${widgetId(widget)}/${widget.size}`}>
            {(widget) => (
              <WidgetCard
                ref={reveal(widgetId(widget()))}
                widget={widget()}
                simulation={props.simulation}
                results={props.results}
                run={props.run}
                frame={grid().frames.get(widgetId(widget()))?.frame ?? { left: 0, top: 0, width: 0, height: 0 }}
                order={shown().map(widgetId)}
                rowLines={grid().frames.get(widgetId(widget()))?.lines ?? 1}
                onOpen={() => opened.set(widget())}
                onPart={(part, view) => parts.set(`${widgetId(widget())}/${part}`, view)}
                onGone={(part, to) => focusAfter(widgetId(widget()), part, to)}
              />
            )}
          </Each>
        </If>
      </View>
      <Spoken text={announcement()} />
      <If when={!editing() && opened() === null && (canUndo() || canRedo())}>
        <UndoKeys />
      </If>
      <If when={notes().length > 0}>
        <View testID="left-out-widgets" class="gap-1">
          <Each of={notes()}>{(note) => <Text class={`${captionText} text-muted-foreground`}>{note()}</Text>}</Each>
        </View>
      </If>
      <If when={layout()?.length === 0}>
        <Text class="py-6 text-center text-sm text-muted-foreground">
          {editing() ? "No widgets. Press “Add widget” to choose some." : "No widgets. Press “Edit widgets” to add some."}
        </Text>
      </If>
      <If
        when={editing()}
        else={
          <View class="flex-row justify-center">
            <Button testID="edit-widgets" label="Edit widgets" look="quiet" onPress={() => setEditing(true)} />
          </View>
        }
      >
        <Gallery decisions={props.results.decisions} onAdded={(id, last) => {
          added = id;
          if (last) focusOn(id, "remove");
        }} onReady={(show) => {
          showGallery = show;
          props.onGallery(show);
        }} />
      </If>
      <WidgetDetail
        widget={opened()}
        simulation={props.simulation}
        results={props.results}
        run={props.run}
        onClose={() => opened.set(null)}
        onShowPosts={props.onShowPosts}
        onShowPerson={props.onShowPerson}
      />
    </View>
  );
}
