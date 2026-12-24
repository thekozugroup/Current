import { signal, Text, View, type ViewRef } from "nsh";
import type { Decision } from "../../../api/types";
import { Button, captionText, Cut, SegmentedControl } from "../../../ui";
import type { Topic } from "../words/subject";
import { addWidget, firstSize, kindAbout, kindName, missingWidgets, sizeNames, sizesOf, type Widget, widgetId, type WidgetSize } from "./layout";
import { changeLayout, layout } from "./layout-store";
import { widgetCorner } from "./parts";

function nameOf({ kind, outcome }: Topic, decisions: readonly Decision[]): string {
  if (kind !== "decisions") return kindName(kind);
  return `Decisions: ${outcome === null ? "all outcomes" : (decisions[outcome]?.prompt ?? "")}`;
}

function GalleryRow(props: { widget: Topic; name: string; first: boolean; ref?: (add: ViewRef) => void; onAdd: (widget: Widget) => void }) {
  const size = signal<WidgetSize>(firstSize(props.widget));
  return (
    <View class={`flex-row items-center gap-4 py-2.5 ${props.first ? "" : "border-t border-border"}`}>
      <View class="min-w-0 flex-1 gap-0.5">
        <Cut class="text-sm font-medium text-foreground">{props.name}</Cut>
        <If when={kindAbout(props.widget)}>
          {(about) => <Cut class={`${captionText} text-muted-foreground`} lines={2}>{about()}</Cut>}
        </If>
      </View>
      <View>
        <SegmentedControl
          label={`Size of ${props.name}`}
          value={size()}
          onChange={(next) => size.set(next)}
          options={sizesOf(props.widget).map((value) => ({ value, label: sizeNames[value] }))}
        />
      </View>
      <Button
        ref={(add) => props.ref?.(add)}
        testID={`add-${widgetId(props.widget)}`}
        label="Add"
        spokenLabel={`Add ${props.name}`}
        onPress={() => props.onAdd({ ...props.widget, size: size() })}
      />
    </View>
  );
}

/** The widgets that are not on the dashboard, each with a size to add it at. */
export function Gallery(props: {
  decisions: readonly Decision[];
  /** `last` tells that nothing is left to add, so that the focus has to go to the widget. */
  onAdded: (id: string, last: boolean) => void;
  /** Given what brings the gallery into view, with the focus on the first widget to add. */
  onReady: (show: () => void) => void;
}) {
  const adds = new Map<string, ViewRef>();
  const missing = () => missingWidgets(layout() ?? [], props.decisions.length);
  return (
    <View
      ref={(view: ViewRef) =>
        props.onReady(() => {
          view.reveal({ vertical: "start" });
          const [first] = missing();
          if (first) adds.get(widgetId(first))?.focus();
        })
      }
      testID="widget-gallery"
      class={`${widgetCorner} gap-1.5 border border-border bg-card px-4 pb-1.5 pt-4`}
    >
      <Text role="header" class="text-sm font-semibold text-foreground">Add widgets</Text>
      <Each of={missing()} key={widgetId}>
        {(widget, index) => (
          <GalleryRow
            widget={widget()}
            name={nameOf(widget(), props.decisions)}
            first={index() === 0}
            ref={(add) => adds.set(widgetId(widget()), add)}
            onAdd={(added) => {
              changeLayout(widgetId(added), (now) => addWidget(now, added), () => `Added: ${nameOf(added, props.decisions)}`);
              props.onAdded(widgetId(added), missing().length === 0);
              // The row goes with its button, so the focus goes to the row that takes its place.
              const next = missing()[Math.min(index(), missing().length - 1)];
              if (next) setTimeout(() => adds.get(widgetId(next))?.focus(), 0);
            }}
          />
        )}
      </Each>
      <If when={missing().length === 0}>
        <Text class="pb-2.5 text-sm text-muted-foreground">Every widget is on the dashboard.</Text>
      </If>
    </View>
  );
}
