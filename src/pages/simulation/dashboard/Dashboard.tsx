import { cleanup, keymap, signal, Text, View, type ViewRef } from "nsh";
import type { Results, Simulation } from "../../../api/types";
import { Button, Dialog } from "../../../ui";
import type { RunStore } from "../run-store";
import { Gallery } from "./Gallery";
import { columnsFor, GAP, isPresent, place, spanOf, type Widget, widgetId } from "./layout";
import { canRedo, canUndo, editing, layout, redo, resetLayout, setEditing, undo } from "./layout-store";
import { WidgetCard } from "./WidgetCard";
import { WidgetDetail } from "./WidgetDetail";

/** The keys of edit mode, bound while it is on. */
function EditKeys(props: { enabled: () => boolean }) {
  const when = (act: () => void) => () => {
    if (props.enabled()) act();
  };
  keymap.bind("mod+z", when(undo), { when: "notEditing" });
  keymap.bind("shift+mod+z", when(redo), { when: "notEditing" });
  keymap.bind("escape", when(() => setEditing(false)), { when: "notEditing" });
  return <></>;
}

function EditBar(props: { onReset: () => void }) {
  return (
    <View class="flex-row items-center gap-2">
      <Text class="min-w-0 flex-1 text-[12px] leading-[15px] text-muted-foreground">
        Drag widgets to move them. The same arrangement is used for every simulation.
      </Text>
      <Button label="Undo" look="quiet" disabled={!canUndo()} onPress={undo} />
      <Button label="Redo" look="quiet" disabled={!canRedo()} onPress={redo} />
      <Button label="Reset to default" onPress={() => props.onReset()} />
      <Button label="Done" look="primary" onPress={() => setEditing(false)} />
    </View>
  );
}

/** The widgets of a simulation on a grid of squares, and what it takes to arrange them. */
export function Dashboard(props: {
  simulation: Simulation;
  results: Results | null;
  run: RunStore;
  onShowPosts: (themeId: string) => void;
  onShowPerson: (agentId: string) => void;
}) {
  const width = signal(0);
  const opened = signal<Widget | null>(null);
  const resetting = signal(false);
  /** A widget that was added and has yet to be brought into view. */
  let added: string | null = null;
  cleanup(() => {
    // The cleanup may run while a page is being drawn, where writing a signal is not allowed.
    if (editing()) setTimeout(() => setEditing(false), 0);
  });

  const shown = () =>
    (layout() ?? []).filter((widget) => editing() || props.results === null || isPresent(widget, props.results.decisions.length));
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
      <If when={editing()}>
        <EditKeys enabled={() => opened() === null && !resetting()} />
        <EditBar onReset={() => resetting.set(true)} />
      </If>
      <View testID="widget-grid" style={{ height: grid().height }} onLayout={({ bounds }) => width.set(bounds.size.width)}>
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
      <Dialog
        open={resetting()}
        onClose={() => resetting.set(false)}
        title="Reset the widgets?"
        message="The current arrangement will be replaced by the default one, in every simulation."
        action="Reset"
        onAction={() => {
          resetting.set(false);
          resetLayout();
        }}
      />
    </View>
  );
}
