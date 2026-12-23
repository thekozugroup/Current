import { signal, Text, View } from "nsh";
import type { Decision } from "../../../api/types";
import { Button, captionText, SegmentedControl } from "../../../ui";
import { Cut } from "../../../viz/Cut";
import { addWidget, firstSize, kindAbout, kindName, missingWidgets, sizeNames, sizesOf, type Widget, widgetId, type WidgetSize } from "./layout";
import { changeLayout, layout } from "./layout-store";
import { widgetCorner } from "./parts";

type Addable = Pick<Widget, "kind" | "outcome">;

function nameOf({ kind, outcome }: Addable, decisions: readonly Decision[]): string {
  if (kind !== "decisions") return kindName(kind);
  return `Decisions: ${outcome === null ? "all outcomes" : (decisions[outcome]?.prompt ?? "")}`;
}

function GalleryRow(props: { widget: Addable; name: string; first: boolean; onAdd: (widget: Widget) => void }) {
  const size = signal<WidgetSize>(firstSize(props.widget));
  return (
    <View class={`flex-row items-center gap-4 py-2.5 ${props.first ? "" : "border-t border-border"}`}>
      <View class="min-w-0 flex-1 gap-0.5">
        <Cut class="text-sm font-medium text-foreground">{props.name}</Cut>
        <Cut class={`${captionText} text-muted-foreground`} lines={2}>{kindAbout(props.widget)}</Cut>
      </View>
      <View>
        <SegmentedControl
          label={`Size of ${props.name}`}
          value={size()}
          onChange={(next) => size.set(next)}
          options={sizesOf(props.widget).map((value) => ({ value, label: sizeNames[value] }))}
        />
      </View>
      <Button testID={`add-${widgetId(props.widget)}`} label="Add" onPress={() => props.onAdd({ ...props.widget, size: size() })} />
    </View>
  );
}

/** The widgets that are not on the dashboard, each with a size to add it at. */
export function Gallery(props: { decisions: readonly Decision[]; onAdded: (id: string) => void }) {
  const missing = () => missingWidgets(layout() ?? [], props.decisions.length);
  return (
    <View testID="widget-gallery" class={`${widgetCorner} gap-1.5 border border-border bg-card px-4 pb-1.5 pt-4`}>
      <Text role="header" class="text-sm font-semibold text-foreground">Add widgets</Text>
      <Each
        of={missing()}
        key={widgetId}
      >
        {(widget, index) => (
          <GalleryRow
            widget={widget()}
            name={nameOf(widget(), props.decisions)}
            first={index() === 0}
            onAdd={(added) => {
              changeLayout((now) => addWidget(now, added));
              props.onAdded(widgetId(added));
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
