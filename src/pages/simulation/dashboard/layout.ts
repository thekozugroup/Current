/** The arrangement of the Overview's widgets: which there are, at which size, in which order. */

export type WidgetSize = "small" | "medium" | "large";
export type WidgetKind =
  | "support" | "sentiment" | "agreement" | "changed" | "opinion" | "decisions" | "themes" | "tone"
  | "segments" | "voices" | "posts" | "activity" | "trust" | "report" | "run";

/** One widget of the dashboard. */
export interface Widget {
  kind: WidgetKind;
  size: WidgetSize;
  /** For Decisions: the position of the outcome it shows, or `null` for all of them. */
  outcome: number | null;
}

/** The widest a simulation's list of outcomes can be. */
export const MAX_OUTCOMES = 8;

export const sizeNames: Record<WidgetSize, string> = { small: "Small", medium: "Medium", large: "Large" };

interface KindFacts {
  name: string;
  sizes: readonly WidgetSize[];
  /** One line on what it shows, for the gallery. */
  about: string;
}

const facts: Record<WidgetKind, KindFacts> = {
  support: { name: "Support", sizes: ["small", "medium"], about: "The share of people who support the statement." },
  sentiment: { name: "Sentiment", sizes: ["small", "medium", "large"], about: "How people feel about it, from negative to positive." },
  agreement: { name: "Agreement", sizes: ["small", "medium"], about: "How close people\u2019s views are to each other." },
  changed: { name: "Minds changed", sizes: ["small", "medium", "large"], about: "How many people ended with another view than they began with." },
  opinion: { name: "Opinion over rounds", sizes: ["medium", "large"], about: "When opinion moved, and what it moved after." },
  decisions: { name: "Decisions", sizes: ["small", "medium"], about: "The answers to one of the outcomes you defined." },
  themes: { name: "Core themes", sizes: ["small", "medium", "large"], about: "The reasons people gave, from their posts." },
  tone: { name: "Tone", sizes: ["small", "medium"], about: "The emotions people reported." },
  segments: { name: "Segments", sizes: ["small", "medium", "large"], about: "How the groups of people differ." },
  voices: { name: "Leading voices", sizes: ["small", "medium", "large"], about: "The people others answered and reacted to most." },
  posts: { name: "Notable posts", sizes: ["medium", "large"], about: "The posts that drew the most reactions." },
  activity: { name: "Activity", sizes: ["small", "medium"], about: "How much people posted and replied." },
  trust: { name: "Checks", sizes: ["small", "medium", "large"], about: "What was checked about the run, and what was found." },
  report: { name: "Report", sizes: ["medium", "large"], about: "The written summary and its findings." },
  run: { name: "Run details", sizes: ["small", "medium"], about: "The model, the calls and the time the run took." },
};
export const widgetKinds = Object.keys(facts) as WidgetKind[];

export const kindName = (kind: WidgetKind): string => facts[kind].name;
export const kindAbout = ({ kind, outcome }: Pick<Widget, "kind" | "outcome">): string =>
  kind === "decisions" && outcome === null ? "The answers to every outcome you defined." : facts[kind].about;

/** The sizes a widget comes in, the smallest first. Every outcome together only fits the largest. */
export const sizesOf = ({ kind, outcome }: Pick<Widget, "kind" | "outcome">): readonly WidgetSize[] =>
  kind === "decisions" && outcome === null ? ["large"] : facts[kind].sizes;

/** The size a widget has when it is added. */
export function firstSize(widget: Pick<Widget, "kind" | "outcome">): WidgetSize {
  const sizes = sizesOf(widget);
  return sizes.includes("medium") ? "medium" : sizes[0];
}

/** What tells a widget from the others. Only Decisions can be there more than once, once for each setting. */
export const widgetId = ({ kind, outcome }: Pick<Widget, "kind" | "outcome">): string =>
  kind === "decisions" ? `decisions-${outcome === null ? "all" : outcome + 1}` : kind;

const widget = (kind: WidgetKind, size: WidgetSize): Widget => ({ kind, size, outcome: null });

/** The arrangement nobody has changed. For the numbers of columns it would leave holes in, there is another below. */
export const defaultLayout: readonly Widget[] = [
  widget("support", "small"),
  widget("sentiment", "small"),
  widget("agreement", "small"),
  widget("changed", "small"),
  widget("opinion", "large"),
  widget("decisions", "large"),
  widget("themes", "medium"),
  widget("tone", "small"),
  widget("trust", "small"),
  widget("segments", "medium"),
  widget("voices", "medium"),
  widget("report", "large"),
  widget("posts", "medium"),
  widget("activity", "small"),
  widget("run", "small"),
];

/** The default where the plain one leaves holes: the same widgets, in the sizes and the order that fill the grid. */
const fittedDefaults = (): Record<number, readonly Widget[]> => ({
  3: [
    widget("support", "medium"), widget("sentiment", "small"), widget("opinion", "large"), widget("agreement", "small"),
    widget("changed", "small"), widget("decisions", "large"), widget("tone", "small"), widget("trust", "small"),
    widget("themes", "medium"), widget("segments", "small"), widget("report", "large"), widget("voices", "small"),
    widget("activity", "small"), widget("posts", "medium"), widget("run", "small"),
  ],
  5: [
    widget("support", "medium"), widget("sentiment", "small"), widget("opinion", "large"), widget("changed", "medium"),
    widget("agreement", "small"), widget("decisions", "large"), widget("tone", "small"), widget("themes", "medium"),
    widget("trust", "small"), widget("segments", "medium"), widget("report", "large"), widget("activity", "small"),
    widget("voices", "medium"), widget("run", "small"), widget("posts", "medium"),
  ],
  6: withSizes(["activity", "run"]),
  7: moveWidget(defaultLayout, "report", "voices", "before"),
  8: withSizes(["activity", "run", "tone", "trust"]),
});

/** The plain default with some of its small widgets medium. */
function withSizes(medium: readonly WidgetKind[]): Widget[] {
  return defaultLayout.map((one) => (medium.includes(one.kind) ? { ...one, size: "medium" } : one));
}

/** At most this many widgets take another size to close holes. */
const RESIZED = 3;

/**
 * The arrangement for `columns` columns while nobody has made one of their own. The widgets of the `spare` kinds are
 * drawn small, as they have nothing to show. A few of the others then take their other size where that closes the holes.
 */
export function defaultFor(columns: number, spare: readonly WidgetKind[] = []): Widget[] {
  const start = [...(fittedDefaults()[columns] ?? defaultLayout)];
  if (spare.length === 0) return start;
  const holes = (layout: readonly Widget[]): number => {
    const sizes = layout.map(({ kind, size }) => (spare.includes(kind) ? "small" : size));
    const units = sizes.reduce((sum, size) => sum + spanOf(size).columns * spanOf(size).rows, 0);
    return place(sizes, columns).rows * columns - units;
  };
  const others: Partial<Record<WidgetSize, WidgetSize>> = { small: "medium", medium: "small" };
  let best = start;
  let least = holes(start);
  const change = (layout: Widget[], from: number, left: number): void => {
    for (let at = from; at < layout.length && least > 0; at++) {
      const { kind, size } = layout[at];
      const other = others[size];
      if (!other || spare.includes(kind) || !sizesOf(layout[at]).includes(other)) continue;
      const next = layout.map((one, index) => (index === at ? { ...one, size: other } : one));
      const free = holes(next);
      if (free < least) [best, least] = [next, free];
      if (left > 1) change(next, at + 1, left - 1);
    }
  };
  // Fewer changes first.
  for (let count = 1; count <= RESIZED && least > 0; count++) change(start, 0, count);
  return best;
}

/* Placement */

export const GAP = 16;
const MIN_UNIT = 164;
const MIN_COLUMNS = 2;
const MAX_COLUMNS = 8;

/** As many columns as fit, and how wide each is when together they fill `width`. */
export function columnsFor(width: number): { columns: number; unit: number } {
  const fitting = Math.floor((width + GAP) / (MIN_UNIT + GAP));
  const columns = Math.min(MAX_COLUMNS, Math.max(MIN_COLUMNS, fitting));
  return { columns, unit: (width - GAP * (columns - 1)) / columns };
}

/** How many units a size takes. */
export const spanOf = (size: WidgetSize): { columns: number; rows: number } => ({
  columns: size === "small" ? 1 : 2,
  rows: size === "large" ? 2 : 1,
});

export interface Place {
  column: number;
  row: number;
}

/** Puts each widget, in order, at the first free place it fits: rows from the top, columns from the left. */
export function place(sizes: readonly WidgetSize[], columns: number): { places: Place[]; rows: number } {
  const taken = new Set<number>();
  const at = (column: number, row: number) => row * columns + column;
  let rows = 0;
  const places = sizes.map((size) => {
    const span = spanOf(size);
    const cells = (column: number, row: number) =>
      Array.from({ length: span.rows * span.columns }, (_, index) =>
        at(column + (index % span.columns), row + Math.floor(index / span.columns)),
      );
    for (let row = 0; ; row++) {
      for (let column = 0; column + span.columns <= columns; column++) {
        const wanted = cells(column, row);
        if (wanted.some((cell) => taken.has(cell))) continue;
        for (const cell of wanted) taken.add(cell);
        rows = Math.max(rows, row + span.rows);
        return { column, row };
      }
    }
  });
  return { places, rows };
}

/* Changes. Each gives a new layout and leaves the old one as it was. */

const indexOf = (layout: readonly Widget[], id: string): number => layout.findIndex((one) => widgetId(one) === id);

export const removeWidget = (layout: readonly Widget[], id: string): Widget[] =>
  layout.filter((one) => widgetId(one) !== id);

/** Adds a widget at the end, unless it is there already. */
export const addWidget = (layout: readonly Widget[], added: Widget): Widget[] =>
  indexOf(layout, widgetId(added)) >= 0 ? [...layout] : [...layout, added];

export const resizeWidget = (layout: readonly Widget[], id: string, size: WidgetSize): Widget[] =>
  layout.map((one) => (widgetId(one) === id && sizesOf(one).includes(size) ? { ...one, size } : one));

/** Puts a widget just before or after another one. */
export function moveWidget(layout: readonly Widget[], id: string, target: string, side: "before" | "after"): Widget[] {
  const moved = layout[indexOf(layout, id)];
  if (!moved || id === target || indexOf(layout, target) < 0) return [...layout];
  const rest = removeWidget(layout, id);
  rest.splice(indexOf(rest, target) + (side === "after" ? 1 : 0), 0, moved);
  return rest;
}

/** The outcome settings Decisions can have for a simulation with `outcomes` outcomes, all of them together first. */
export const outcomeSettings = (outcomes: number): (number | null)[] => [
  null,
  ...Array.from({ length: Math.min(outcomes, MAX_OUTCOMES) }, (_, index) => index),
];

/** Whether the simulation has what the widget is about. */
export const isPresent = ({ kind, outcome }: Widget, outcomes: number): boolean =>
  kind !== "decisions" || outcome === null || outcome < outcomes;

/** The widgets that can still be added. */
export function missingWidgets(layout: readonly Widget[], outcomes: number): Pick<Widget, "kind" | "outcome">[] {
  return widgetKinds
    .flatMap((kind) => (kind === "decisions" ? outcomeSettings(outcomes) : [null]).map((outcome) => ({ kind, outcome })))
    .filter((one) => indexOf(layout, widgetId(one)) < 0);
}

/* Keeping */

const VERSION = 1;

export const writeLayout = (layout: readonly Widget[]): string => JSON.stringify({ version: VERSION, widgets: layout });

function readWidget(stored: unknown): Widget | null {
  if (typeof stored !== "object" || stored === null) return null;
  const { kind, size, outcome = null } = stored as Record<string, unknown>;
  if (typeof kind !== "string" || !Object.hasOwn(facts, kind)) return null;
  const isPosition = typeof outcome === "number" && Number.isInteger(outcome) && outcome >= 0 && outcome < MAX_OUTCOMES;
  if (outcome !== null && !(kind === "decisions" && isPosition)) return null;
  const read = { kind: kind as WidgetKind, outcome: outcome as number | null };
  return sizesOf(read).includes(size as WidgetSize) ? { ...read, size: size as WidgetSize } : null;
}

/** The layout a stored text holds, without what this version cannot show. `null`, for the default, when nothing is left. */
export function readLayout(text: string | null): Widget[] | null {
  let stored: unknown;
  try {
    stored = JSON.parse(text ?? "");
  } catch {
    return null;
  }
  const { version, widgets } = (stored ?? {}) as { version?: unknown; widgets?: unknown };
  if (version !== VERSION || !Array.isArray(widgets)) return null;
  const layout = widgets.reduce<Widget[]>((kept, entry) => {
    const read = readWidget(entry);
    return read ? addWidget(kept, read) : kept;
  }, []);
  // An empty dashboard can only have been stored on purpose.
  return layout.length > 0 || widgets.length === 0 ? layout : null;
}
