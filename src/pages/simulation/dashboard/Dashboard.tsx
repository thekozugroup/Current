import { cleanup, signal, Text, View, type ViewRef } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { Button } from "../../../ui";
import type { RunStore } from "../run-store";
import { Gallery } from "./Gallery";
import { columnsFor, defaultLayout, GAP, isPresent, place, spanOf, type Widget, widgetId } from "./layout";
import { editing, followSpare, layout, setColumns, setEditing } from "./layout-store";
import { isSpare } from "./readings";
import { WidgetCard } from "./WidgetCard";
import { WidgetDetail } from "./WidgetDetail";

/** The widgets of a simulation on a grid of squares, and those that can be added to it. */
export function Dashboard(props: {
  simulation: Simulation;
  results: Results | null;
  run: RunStore;
  onShowPosts: (themeId: string) => void;
  onShowPerson: (agentId: string) => void;
}) {
  const width = signal(0);
  const opened = signal<Widget | null>(null);
  /** A widget that was added and has yet to be brought into view. */
  let added: string | null = null;
  cleanup(() => {
    // The cleanup may run while a page is being drawn, where writing a signal is not allowed.
    if (editing()) setTimeout(() => setEditing(false), 0);
  });

  /** Whether one sentence is all a widget has here, which a small one has room for. */
  const isEmptyHere = (widget: Widget) =>
    props.results !== null &&
    isPresent(widget, props.results.decisions.length) &&
    isSpare(widget, props.simulation, props.results);
  // The default closes the holes that these leave. A signal is not written while a page is being drawn.
  let unfollow: (() => void) | null = null;
  const start = setTimeout(() => (unfollow = followSpare(() => defaultLayout.filter(isEmptyHere).map(({ kind }) => kind))), 0);
  cleanup(() => {
    clearTimeout(start);
    setTimeout(() => unfollow?.(), 0);
  });
  const shown = () =>
    (layout() ?? [])
      .filter((widget) => editing() || props.results === null || isPresent(widget, props.results.decisions.length))
      .map((widget): Widget => (isEmptyHere(widget) ? { ...widget, size: "small" } : widget));
  const grid = () => {
    const { columns, unit } = columnsFor(width());
    const { places, rows } = place(shown().map(({ size }) => size), columns);
    const along = (units: number) => units * unit + (units - 1) * GAP;
    return {
      height: Math.max(0, along(rows)),
      frames: new Map(
        shown().map((widget, index) => {
          const span = spanOf(widget.size);
          const { column, row } = places[index];
          return [
            widgetId(widget),
            { left: column * (unit + GAP), top: row * (unit + GAP), width: along(span.columns), height: along(span.rows) },
          ];
        }),
      ),
    };
  };
  const reveal = (id: string) => (view: ViewRef) => {
    if (added !== id) return;
    added = null;
    setTimeout(() => view.reveal({ vertical: "nearest" }), 50);
  };
  return (
    <View class="gap-4">
      <View testID="widget-grid" style={{ height: grid().height }} onLayout={({ bounds }) => {
          width.set(bounds.size.width);
          setColumns(columnsFor(bounds.size.width).columns);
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
                frame={grid().frames.get(widgetId(widget())) ?? { left: 0, top: 0, width: 0, height: 0 }}
                onOpen={() => opened.set(widget())}
              />
            )}
          </Each>
        </If>
      </View>
      <If when={layout() !== null && shown().length === 0}>
        <Text class="py-6 text-center text-sm text-muted-foreground">There are no widgets on the dashboard.</Text>
      </If>
      <If
        when={editing()}
        else={
          <View class="flex-row justify-center">
            <Button testID="edit-widgets" label="Edit widgets" look="quiet" onPress={() => setEditing(true)} />
          </View>
        }
      >
        <Gallery decisions={props.results?.decisions ?? []} onAdded={(id) => (added = id)} />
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
